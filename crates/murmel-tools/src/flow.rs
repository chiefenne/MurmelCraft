//! The `flow.*` tools: the flow space of CAD parts (requirements FS-09 to
//! FS-16, FS-18, the Flow space step of the Prepare for meshing panel).
//! Openings are found and marked on the parts, closed with caps, extended by
//! straight ducts, and the space behind them becomes the model the later
//! steps work on. Several parts are taken together: their gaps are closed or
//! kept one by one, each space has a name, and each part a kind and a
//! material. The search, the caps and the file are KoflCraft's crate `mesh-flow`
//! ([`murmel_engine::flow_space`]), so `kofl mesh PART.flow.toml` meshes
//! what is seen here.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::flow_space::{At, Edit, FlowFacts};
use murmel_mesh::MeshError;
use murmel_mesh::flow_space::{GapState, Kind, Role};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

fn diag(e: MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn facts(s: &Session) -> Value {
    json!(if s.flow_waits {
        s.flow_facts_whole()
    } else {
        s.flow_facts()
    })
}

/// The openings, the spaces they make or why they make none, and what is
/// shown: the answer of every tool that changes them.
fn done(s: &mut Session, extra: Value) -> Run {
    s.redraw();
    let mut out = json!({"flow": facts(s)});
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
    Ok(out)
}

fn role_schema() -> Value {
    json!({"type": "string", "enum": Role::ALL.map(Role::name), "description": "what the opening is for; wall closes it"})
}

fn number() -> Value {
    json!({"type": "integer", "minimum": 0})
}

fn edges() -> Value {
    json!({"type": "array", "items": number(), "minItems": 1})
}

fn point() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3})
}

fn at_schema(what: &str) -> Value {
    json!({
        "description": what,
        "oneOf": [
            object(json!({"edge": number()}), &["edge"]),
            object(json!({"edges": edges()}), &["edges"]),
            object(json!({"edge_near": object(json!({"edge": number(), "near": point()}), &["edge", "near"])}), &["edge_near"]),
            object(json!({"rim": object(json!({"edges": edges(), "centre": point()}), &["edges", "centre"])}), &["rim"]),
            object(json!({"face": number()}), &["face"]),
            object(json!({"point": point()}), &["point"]),
            object(json!({"ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}}), &["ndc"]),
        ]
    })
}

const POINTING: &str = "a CAD edge of the opening by its number in the STEP file (edge), all CAD edges round it (edges), either with a place where another part cuts the edge into several rims (edge_near: a point on the rim; rim: its centre, as flow.find gives them), the CAD face the hole is in (face), a point on that face (point, metres: the hole nearest it), or a point of the view (ndc, -1..1, y up: the CAD edge there, else the face)";

fn names(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "string"}, "minItems": 1, "description": what})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartsIn {
    parts: Option<Vec<String>>,
}

pub(crate) fn parts_schema() -> Value {
    object(
        json!({"parts": names("the solid parts of the STEP file taken together; default those chosen, else all the file shows")}),
        &[],
    )
}

// ---- flow.status, flow.find, flow.at ------------------------------------------

pub(crate) fn flow_status(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let _: In = parse(input)?;
    Ok(json!({"flow": s.flow_facts_whole(), "saves_to": s.flow_path()}))
}

pub(crate) fn flow_find(input: Value, s: &mut Session) -> Run {
    let i: PartsIn = parse(input)?;
    let (ready, openings) = s.flow_found(i.parts.as_deref()).map_err(diag)?;
    let gaps = s.flow_gap_list(&ready);
    Ok(json!({"parts": ready.names(), "openings": openings, "gaps": gaps}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtIn {
    at: At,
}

pub(crate) fn at_input() -> Value {
    object(json!({"at": at_schema(POINTING)}), &["at"])
}

pub(crate) fn flow_at(input: Value, s: &mut Session) -> Run {
    let i: AtIn = parse(input)?;
    Ok(json!({"opening": s.flow_at(&i.at).map_err(diag)?}))
}

// ---- the marks -----------------------------------------------------------------

pub(crate) fn flow_propose(input: Value, s: &mut Session) -> Run {
    let i: PartsIn = parse(input)?;
    s.flow_propose(i.parts.as_deref()).map_err(diag)?;
    done(s, json!({}))
}

// ---- several parts ---------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChosenIn {
    parts: Option<Vec<String>>,
    wall_per_part: Option<bool>,
}

pub(crate) fn chosen_schema() -> Value {
    object(
        json!({
            "parts": names("the solid parts the flow space is taken out of, all of them; what was marked stays where these parts still have it"),
            "wall_per_part": {"type": "boolean", "description": "whether the walls of each part are a patch of their own (PART_wall), not all one patch wall"},
        }),
        &[],
    )
}

pub(crate) fn flow_parts(input: Value, s: &mut Session) -> Run {
    let i: ChosenIn = parse(input)?;
    if i.parts.is_none() && i.wall_per_part.is_none() {
        return Err(Diagnostic::new("TOOL002", "give parts or wall_per_part"));
    }
    let n = (s.flow_parts(i.parts.as_deref(), i.wall_per_part)).map_err(diag)?;
    done(s, json!({"removed": n}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GapIn {
    gaps: Option<Vec<usize>>,
    state: Option<GapState>,
    limit: Option<f64>,
}

pub(crate) fn gap_schema() -> Value {
    object(
        json!({
            "gaps": {"type": "array", "items": number(), "description": "the gaps by their place in flow.gaps of flow.status, counted from 0; without it all of them"},
            "state": {"type": "string", "enum": ["ask", "close", "keep"], "description": "close: the two parts are taken as touching there; keep: the fluid goes into it; ask: not decided"},
            "limit": {"type": "number", "minimum": 0, "description": "the widest gap that is listed, metres; 0 for the usual one (0.3 % of the size of the parts)"},
        }),
        &[],
    )
}

pub(crate) fn flow_gap(input: Value, s: &mut Session) -> Run {
    let i: GapIn = parse(input)?;
    if i.state.is_none() && i.limit.is_none() {
        return Err(Diagnostic::new("TOOL002", "give state or limit"));
    }
    if i.state.is_none() && i.gaps.is_some() {
        return Err(Diagnostic::new("TOOL002", "give the state these gaps get"));
    }
    s.flow_gaps(i.gaps.as_deref(), i.state, i.limit)
        .map_err(diag)?;
    let left = (s.flow_facts()).map_or(0, |f| f.gaps.iter().filter(|g| g.asks()).count());
    done(s, json!({"to_decide": left}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpaceIn {
    space: String,
    name: Option<String>,
    take: Option<bool>,
}

pub(crate) fn space_schema() -> Value {
    object(
        json!({
            "space": {"type": "string", "description": "the name of a space in flow.status"},
            "name": {"type": "string", "description": "its new name; openings named after the space follow it"},
            "take": {"type": "boolean", "description": "whether it is part of the model and of the file; one space at least stays"},
        }),
        &["space"],
    )
}

pub(crate) fn flow_space(input: Value, s: &mut Session) -> Run {
    let i: SpaceIn = parse(input)?;
    if i.name.is_none() && i.take.is_none() {
        return Err(Diagnostic::new("TOOL002", "give name or take"));
    }
    s.flow_space(&i.space, i.name.as_deref(), i.take)
        .map_err(diag)?;
    done(s, json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SolidIn {
    parts: Option<Vec<String>>,
    kind: Option<Kind>,
    material: Option<String>,
}

pub(crate) fn solid_schema() -> Value {
    object(
        json!({
            "parts": names("the parts by name; without it all the flow space is taken out of"),
            "kind": {"type": "string", "enum": Kind::ALL.map(Kind::name), "description": "what the part is for a solver"},
            "material": {"type": "string", "description": "what it is made of, in the words you want; empty for not known"},
        }),
        &[],
    )
}

pub(crate) fn flow_solid(input: Value, s: &mut Session) -> Run {
    let i: SolidIn = parse(input)?;
    if i.kind.is_none() && i.material.is_none() {
        return Err(Diagnostic::new("TOOL002", "give kind or material"));
    }
    s.flow_solid(i.parts.as_deref(), i.kind, i.material.as_deref())
        .map_err(diag)?;
    done(s, json!({}))
}

// ---- one opening -----------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkIn {
    at: At,
    name: Option<String>,
    role: Option<Role>,
    #[serde(default)]
    extend: f64,
}

pub(crate) fn mark_schema() -> Value {
    object(
        json!({
            "at": at_schema(POINTING),
            "name": {"type": "string", "description": "its patch name (default: the CAD file's name for it, else its role with a number)"},
            "role": role_schema(),
            "extend": {"type": "number", "minimum": 0, "description": "the length of a straight duct in front of it, metres (default 0: none)"},
        }),
        &["at"],
    )
}

pub(crate) fn flow_mark(input: Value, s: &mut Session) -> Run {
    let i: MarkIn = parse(input)?;
    let k = s
        .flow_mark(&i.at, i.name.as_deref(), i.role, i.extend)
        .map_err(diag)?;
    let name = (s.flow_facts()).and_then(|f| f.openings.get(k).map(|o| o.name.clone()));
    done(s, json!({"marked": name}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditIn {
    opening: String,
    name: Option<String>,
    role: Option<Role>,
    extend: Option<f64>,
    #[serde(default)]
    flip: bool,
    space: Option<String>,
}

pub(crate) fn edit_schema() -> Value {
    object(
        json!({
            "opening": {"type": "string", "description": "the opening's name now"},
            "name": {"type": "string", "description": "its new name"},
            "role": role_schema(),
            "extend": {"type": "number", "minimum": 0, "description": "the length of the straight duct in front of it, metres; 0 for none"},
            "flip": {"type": "boolean", "description": "turn its direction round: the fluid is on the other side of it"},
            "space": {"type": "string", "description": "the name of the space it leads into; openings of one space have the same, openings that must stay apart another one; empty for none"},
        }),
        &["opening"],
    )
}

pub(crate) fn flow_edit(input: Value, s: &mut Session) -> Run {
    let i: EditIn = parse(input)?;
    let edit = Edit {
        name: i.name,
        role: i.role,
        extend: i.extend,
        flip: i.flip,
        space: i.space,
    };
    if edit == Edit::default() {
        return Err(Diagnostic::new(
            "TOOL002",
            "give what to change: name, role, extend, flip or space",
        ));
    }
    s.flow_edit(&i.opening, &edit).map_err(diag)?;
    done(s, json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveIn {
    openings: Option<Vec<String>>,
}

pub(crate) fn remove_schema() -> Value {
    object(
        json!({"openings": {"type": "array", "items": {"type": "string"}, "description": "the names of the openings; without it every mark goes"}}),
        &[],
    )
}

pub(crate) fn flow_remove(input: Value, s: &mut Session) -> Run {
    let i: RemoveIn = parse(input)?;
    let n = s.flow_remove(i.openings.as_deref()).map_err(diag)?;
    done(s, json!({"removed": n}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InsideIn {
    faces: Option<Vec<usize>>,
    at: Option<At>,
}

pub(crate) fn inside_schema() -> Value {
    object(
        json!({
            "faces": {"type": "array", "items": number(), "description": "all the CAD faces named as touched by the fluid; empty: every space behind the openings"},
            "at": at_schema("one CAD face (face, point or ndc) to name, or to take back when it is named"),
        }),
        &[],
    )
}

pub(crate) fn flow_inside(input: Value, s: &mut Session) -> Run {
    let i: InsideIn = parse(input)?;
    if i.faces.is_none() && i.at.is_none() {
        return Err(Diagnostic::new("TOOL002", "give faces or at"));
    }
    s.flow_inside(i.faces, i.at.as_ref()).map_err(diag)?;
    done(s, json!({}))
}

// ---- the model and the file -------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UseIn {
    on: bool,
}

pub(crate) fn use_schema() -> Value {
    object(
        json!({"on": {"type": "boolean", "description": "true: the flow space becomes the model; false: the part again"}}),
        &["on"],
    )
}

pub(crate) fn flow_use(input: Value, s: &mut Session) -> Run {
    let i: UseIn = parse(input)?;
    s.flow_use(i.on).map_err(diag)?;
    done(s, json!({"step": crate::step::facts(s)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveIn {
    path: Option<PathBuf>,
    #[serde(default)]
    overwrite: bool,
}

pub(crate) fn save_schema() -> Value {
    object(
        json!({
            "path": {"type": "string", "description": "NAME.flow.toml in the folder of the STEP file (default: the file read or written last, else the STEP file's name)"},
            "overwrite": {"type": "boolean", "description": "replace a file that was not read or written here (default false)"},
        }),
        &[],
    )
}

pub(crate) fn flow_save(input: Value, s: &mut Session) -> Run {
    let i: SaveIn = parse(input)?;
    let path = s.flow_save(i.path.as_deref(), i.overwrite).map_err(diag)?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let next = s.flow_facts().map(|f| next_step(&f, &name));
    done(s, json!({"files": [path], "next": next}))
}

/// What to do with the file `name`: how KoflCraft meshes it, or what is
/// still open.
fn next_step(f: &FlowFacts, name: &str) -> String {
    let taken: Vec<&str> = (f.spaces.iter().filter(|s| s.taken))
        .map(|s| s.name.as_str())
        .collect();
    let left = f.gaps.iter().filter(|g| g.asks()).count();
    if !f.closed {
        "the openings make no closed space yet (flow.problem says why): KoflCraft refuses the file until they do".into()
    } else if left > 0 {
        format!(
            "{left} gaps between the parts wait for an answer (flow.gap: close or keep): KoflCraft refuses the file until they have one"
        )
    } else if let [_] | [] = taken[..] {
        format!("kofl mesh {name} OUT meshes it on the exact CAD faces")
    } else {
        format!(
            "kofl mesh {name} OUT --space NAME meshes one of the spaces on the exact CAD faces: {}",
            taken.join(", ")
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadIn {
    path: PathBuf,
}

pub(crate) fn load_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "a flow space file (.flow.toml) of the open STEP file"}}),
        &["path"],
    )
}

pub(crate) fn flow_load(input: Value, s: &mut Session) -> Run {
    let i: LoadIn = parse(input)?;
    s.flow_load(&i.path).map_err(diag)?;
    done(s, json!({"read": i.path}))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use murmel_engine::{Session, Tokens};
    use serde_json::{Value, json};

    use crate::call;

    /// A folder of its own with a copy of the CAD part `name`.
    fn folder(test: &str, name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("murmel-flow-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/step")
            .join(name);
        let to = dir.join(name);
        std::fs::copy(from, &to).unwrap();
        (dir, to)
    }

    fn session() -> Session {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s
    }

    fn run(s: &mut Session, id: &str, input: Value) -> Value {
        let e = call(id, input, s);
        assert!(e.ok(), "{id}: {:?}", e.diagnostics);
        e.result
    }

    fn refused(s: &mut Session, id: &str, input: Value) -> (String, String) {
        let mut e = call(id, input, s);
        assert!(!e.ok(), "{id} is refused");
        let d = e.diagnostics.remove(0);
        (d.code.to_string(), d.message)
    }

    fn names(s: &mut Session) -> Vec<String> {
        let r = run(s, "patch.list", json!({}));
        let all = r["patches"].as_array().unwrap().iter();
        all.map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    }

    fn litres(flow: &Value) -> f64 {
        flow["spaces"][0]["volume"].as_f64().unwrap() * 1000.0
    }

    /// Invariant (FS-09 to FS-14, FS-18): of a pipe bend drawn as metal, Auto marks
    /// its two ends and none of the sixteen ends of the bolt holes, and says why; the
    /// space behind them has the volume the CAD kernel gives
    /// (0.0235091 litres); using it makes it the model, whose patches are
    /// the openings and the wall; a duct adds its volume and its own wall;
    /// a new name reaches the patch; each change is one undo step, also
    /// back to the metal; the file written holds all of it, and opening it
    /// or a session shows the same model. Breaks when the panel's model and
    /// the file KoflCraft meshes from disagree.
    #[test]
    fn the_flow_space_of_a_pipe_bend_from_marks_to_file() {
        let (dir, step) = folder("bend", "flanged_elbow.step");
        let mut s = session();
        run(&mut s, "mesh.open", json!({"path": step}));
        let r = run(&mut s, "flow.status", json!({}));
        assert_eq!(r["flow"]["closed"], false);
        assert_eq!(r["flow"]["parts"].as_array().unwrap().len(), 1);
        let metal = run(&mut s, "step.status", json!({}))["step"]["triangles"].clone();

        let r = run(&mut s, "flow.find", json!({}));
        let found = r["openings"].as_array().unwrap();
        let of = |rank: &str| found.iter().filter(|f| f["rank"] == rank).count();
        assert_eq!((of("likely"), of("unlikely")), (2, 16), "{found:#?}");
        assert!(found[0]["reason"].as_str().unwrap().len() > 10);

        assert_eq!(
            refused(&mut s, "flow.use", json!({"on": true})).0,
            "FLOW004"
        );
        let r = run(&mut s, "flow.propose", json!({}));
        let flow = &r["flow"];
        assert_eq!(
            (&flow["closed"], &flow["used"]),
            (&json!(true), &json!(false))
        );
        assert_eq!(flow["openings"][0]["role"], "inlet");
        assert_eq!(flow["openings"][1]["role"], "outlet");
        let plain = litres(flow);
        assert!((plain / 0.023509120 - 1.0).abs() < 2e-5, "{plain}");

        let r = run(&mut s, "flow.use", json!({"on": true}));
        assert_eq!(r["flow"]["used"], true);
        assert_eq!(names(&mut s), ["inlet", "outlet", "wall"]);
        let r = run(&mut s, "prepare.status", json!({}));
        assert_eq!(
            r["steps"][0],
            json!({"step": "flow_space", "state": "done"})
        );

        // 10 mm in front of the outlet of 20 mm diameter
        let change = json!({"opening": "outlet", "extend": 0.01, "name": "to_pump"});
        let r = run(&mut s, "flow.edit", change);
        let d = r["flow"]["openings"][1]["diameter"].as_f64().unwrap();
        let duct = std::f64::consts::FRAC_PI_4 * d * d * 0.01 * 1000.0;
        let long = litres(&r["flow"]);
        assert!((long / (plain + duct) - 1.0).abs() < 1e-4, "{long}");
        assert_eq!(names(&mut s), ["inlet", "to_pump", "to_pump_duct", "wall"]);
        run(
            &mut s,
            "patch.rename",
            json!({"from": "inlet", "to": "from_tank"}),
        );
        let r = run(&mut s, "flow.status", json!({}));
        assert_eq!(r["flow"]["openings"][0]["name"], "from_tank");

        // written beside the STEP file, for KoflCraft
        let r = run(&mut s, "flow.save", json!({}));
        let file = dir.join("flanged_elbow.flow.toml");
        assert_eq!(r["files"], json!([file]));
        assert_eq!(r["flow"]["file"]["unsaved_changes"], false);
        let mut t = session();
        run(&mut t, "mesh.open", json!({"path": file}));
        assert_eq!(names(&mut t), names(&mut s));
        let there = run(&mut t, "flow.status", json!({}));
        // the file gives a place to a nanometre
        let choices = |flow: &Value| {
            let mut flow = flow.clone();
            for o in flow["openings"].as_array_mut().unwrap() {
                let o = o.as_object_mut().unwrap();
                for key in ["centre", "out", "diameter"] {
                    assert!(o.remove(key).is_some(), "{key}");
                }
            }
            flow
        };
        assert_eq!(choices(&there["flow"]), choices(&r["flow"]));

        // a session keeps the choices, saved or not
        run(
            &mut s,
            "flow.edit",
            json!({"opening": "to_pump", "extend": 0.02}),
        );
        let kept = dir.join("bend.murmel");
        run(&mut s, "session.save", json!({"path": kept}));
        let mut u = session();
        let r = run(&mut u, "session.load", json!({"path": kept}));
        assert_eq!(r["warnings"], json!([]));
        let (a, b) = (
            choices(&run(&mut s, "flow.status", json!({}))["flow"]),
            choices(&run(&mut u, "flow.status", json!({}))["flow"]),
        );
        assert_eq!(
            (&a["openings"], &a["spaces"]),
            (&b["openings"], &b["spaces"])
        );
        assert_eq!(refused(&mut u, "prepare.undo", json!({})).0, "PATCH006");

        // back step by step to the metal
        for want in ["flow.edit", "patch.rename", "flow.edit", "flow.use"] {
            let r = run(&mut s, "prepare.undo", json!({}));
            assert_eq!(
                (&r["undone"], &r["step"]),
                (
                    &json!(want),
                    &json!(if want == "patch.rename" {
                        "patches"
                    } else {
                        "flow_space"
                    })
                )
            );
        }
        let r = run(&mut s, "step.status", json!({}));
        assert_eq!(r["step"]["triangles"], metal);
        let r = run(&mut s, "prepare.undo", json!({}));
        assert_eq!(r["undone"], "flow.propose");
        let r = run(&mut s, "flow.status", json!({}));
        assert_eq!(r["flow"]["openings"], json!([]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant (FS-10 to FS-13): an opening is marked by one CAD edge or
    /// by the end face it is in; the hole still open is named with its size
    /// and place, and marking it closes the space; an edge of the outside,
    /// a mark twice and an unknown name are refused and change nothing; a
    /// part with two passages gives two spaces, and naming a face of one
    /// leaves that one. Breaks when a mark is keyed by triangles, or a
    /// refusal leaves half a change.
    #[test]
    fn openings_by_edge_and_face_and_what_is_left_open() {
        let (dir, step) = folder("plate", "two_channels.step");
        let mut s = session();
        run(
            &mut s,
            "mesh.open",
            json!({"path": step, "resolution": "coarse"}),
        );
        let r = run(&mut s, "flow.find", json!({}));
        let found = r["openings"].as_array().unwrap().clone();
        assert_eq!(found.len(), 4);
        let edge = |k: usize| found[k]["edges"][0].clone();
        let same = |a: usize, b: usize| found[a]["space"] == found[b]["space"];
        let other = (1..4).find(|&k| same(0, k)).unwrap();
        let away: Vec<usize> = (1..4).filter(|&k| !same(0, k)).collect();

        let r = run(&mut s, "flow.mark", json!({"at": {"edge": edge(0)}}));
        assert_eq!(r["marked"], "inlet");
        let problem = &r["flow"]["problem"];
        assert_eq!(
            problem["holes"].as_array().unwrap().len(),
            1,
            "{problem:#?}"
        );
        assert_eq!(problem["holes"][0]["edges"], found[other]["edges"]);
        let e = refused(&mut s, "flow.mark", json!({"at": {"edge": edge(0)}}));
        assert_eq!(e.0, "FLOW003");
        assert!(e.1.contains("inlet"), "{}", e.1);

        // the end face holds two holes: the one nearest the point
        let at = found[other]["centre"].clone();
        let r = run(
            &mut s,
            "flow.at",
            json!({"at": {"edges": found[other]["edges"]}}),
        );
        assert_eq!(r["opening"]["marked"], json!(null));
        assert_eq!(r["opening"]["centre"], at);
        let r = run(
            &mut s,
            "flow.mark",
            json!({"at": {"edges": found[other]["edges"]}}),
        );
        assert_eq!(
            (&r["marked"], &r["flow"]["closed"]),
            (&json!("outlet"), &json!(true))
        );

        // a hole closed by a wall is no opening of the mesh
        for (n, &k) in away.iter().enumerate() {
            let role = ["wall", "outlet"][n];
            run(
                &mut s,
                "flow.mark",
                json!({"at": {"edge": edge(k)}, "role": role, "extend": 0.0}),
            );
        }
        let r = run(&mut s, "flow.status", json!({}));
        assert_eq!(r["flow"]["spaces"].as_array().unwrap().len(), 2);
        let face = r["flow"]["spaces"][0]["cad_faces"][0].clone();
        let r = run(&mut s, "flow.inside", json!({"faces": [face]}));
        assert_eq!(r["flow"]["spaces"].as_array().unwrap().len(), 1);
        let e = refused(&mut s, "flow.inside", json!({"faces": [9999]}));
        assert_eq!(e.0, "FLOW002");
        run(&mut s, "flow.inside", json!({"faces": []}));

        // refused, and nothing changed
        let before = run(&mut s, "flow.status", json!({}));
        for (id, input, code) in [
            (
                "flow.edit",
                json!({"opening": "nobody", "extend": 0.1}),
                "FLOW002",
            ),
            (
                "flow.edit",
                json!({"opening": "inlet", "name": "outlet"}),
                "FLOW003",
            ),
            (
                "flow.edit",
                json!({"opening": "inlet", "name": "a b"}),
                "FLOW003",
            ),
            ("flow.edit", json!({"opening": "inlet"}), "TOOL002"),
            ("flow.inside", json!({}), "TOOL002"),
            ("flow.mark", json!({"at": {"edge": 100_000}}), "FLOW002"),
            (
                "flow.save",
                json!({"path": dir.join("plate.toml")}),
                "FLOW005",
            ),
            (
                "flow.save",
                json!({"path": "/nowhere/plate.flow.toml"}),
                "FLOW005",
            ),
            ("flow.load", json!({"path": step}), "FLOW005"),
        ] {
            assert_eq!(refused(&mut s, id, input.clone()).0, code, "{id} {input}");
        }
        assert_eq!(run(&mut s, "flow.status", json!({})), before);

        // a file of someone else is not written over
        let theirs = dir.join("theirs.flow.toml");
        std::fs::write(&theirs, "mine").unwrap();
        let e = refused(&mut s, "flow.save", json!({"path": theirs}));
        assert_eq!(e.0, "FLOW005");
        run(
            &mut s,
            "flow.save",
            json!({"path": theirs, "overwrite": true}),
        );
        let n = run(&mut s, "flow.remove", json!({}));
        assert_eq!(
            (&n["removed"], &n["flow"]["openings"]),
            (&json!(4), &json!([]))
        );
        let r = run(&mut s, "flow.load", json!({"path": theirs}));
        assert_eq!(r["flow"]["openings"].as_array().unwrap().len(), 4);

        // the STEP file changed: its edges may have other numbers
        let mut text = std::fs::read_to_string(&step).unwrap();
        text.push('\n');
        std::fs::write(&step, text).unwrap();
        assert_eq!(
            refused(&mut session(), "mesh.open", json!({"path": theirs})).0,
            "MESH035"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant (FS-10): pointing at the picture finds the CAD edge under
    /// the pointer within ten pixels, only where it can be seen, else the
    /// end face with its hole; a triangle surface has no flow space
    /// (FLOW001). Breaks when an edge behind the part takes the click.
    #[test]
    fn a_click_on_the_rim_marks_the_opening_seen() {
        let (dir, step) = folder("click", "flanged_elbow.step");
        let mut s = session();
        s.viewport = [800.0, 600.0];
        run(&mut s, "mesh.open", json!({"path": step}));
        let r = run(&mut s, "flow.find", json!({}));
        let rims: Vec<Value> = (r["openings"].as_array().unwrap().iter())
            .take(2)
            .cloned()
            .collect();
        let vec = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap());
        for rim in &rims {
            let (out, c) = (vec(&rim["out"]), vec(&rim["centre"]));
            let radius = rim["diameter"].as_f64().unwrap() / 2.0;
            // the top of the rim on the screen, the eye on the side `d`
            let look = |s: &mut Session, d: [f64; 3]| {
                s.camera.yaw_deg = d[1].atan2(d[0]).to_degrees();
                s.camera.pitch_deg = d[2].asin().to_degrees();
                s.fit();
                let up = s.camera.basis().1.to_array();
                let on = [0, 1, 2].map(|i| c[i] + radius * up[i]);
                let m = &s.mesh.as_ref().unwrap().surface;
                (s.camera.projector(m.origin, m.radius, s.aspect()))(on).unwrap()
            };
            // three pixels beside the rim, looking into the opening
            let [x, y] = look(&mut s, out);
            let at = json!({"at": {"ndc": [x + 6.0 / 800.0, y]}});
            let r = run(&mut s, "flow.at", at);
            assert_eq!(r["opening"]["edges"], rim["edges"]);
            assert_eq!(r["opening"]["rank"], "likely");
            // from behind the flange hides it
            let at = look(&mut s, out.map(|x| -x));
            let seen = s.cad_edge_at(at, 3.0).map(|(e, _)| json!(e));
            let edges = rim["edges"].as_array().unwrap();
            assert!(seen.is_none_or(|e| !edges.contains(&e)));
        }
        let stl =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/stl/box-named.stl");
        run(&mut s, "mesh.open", json!({"path": stl}));
        assert_eq!(refused(&mut s, "flow.find", json!({})).0, "FLOW001");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Of a pipe in two halves through a tank, the numbers of the CAD
    /// kernel (mm³) with every gap closed.
    const SHELL: f64 = 57604.867681;
    const TUBE: f64 = 4021.238597;

    /// The volume of the space `name` in mm³.
    fn volume(flow: &Value, name: &str) -> f64 {
        let all = flow["spaces"].as_array().unwrap();
        let s = all.iter().find(|s| s["name"] == name);
        s.unwrap_or_else(|| panic!("{name} in {all:#?}"))["volume"]
            .as_f64()
            .unwrap()
            * 1e9
    }

    fn close_to(got: f64, want: f64) {
        assert!((got / want - 1.0).abs() < 3e-5, "{got}, not {want}");
    }

    /// Invariant (FS-11, FS-15, FS-16, FS-18): a pipe through a tank gives
    /// two spaces at once, the air in the tank and the water in the pipe,
    /// with the volumes of the CAD kernel; the three gaps between the parts
    /// are listed with their width, and KoflCraft waits until each has an
    /// answer; closing them changes no volume, keeping the one between the
    /// halves joins water and air and is refused with its place; a space
    /// gets a name that its openings follow, and can be left out; kind and
    /// material of the parts, the names and the answers are in the file and
    /// come back from it and from a session; each change is one undo step.
    /// Breaks when a gap is closed silently, or two fluids become one.
    #[test]
    fn two_fluids_and_three_gaps_of_an_assembly() {
        let (dir, step) = folder("assembly", "loose_pipe.step");
        let mut s = session();
        run(&mut s, "mesh.open", json!({"path": step}));
        let r = run(&mut s, "flow.find", json!({}));
        assert_eq!(
            r["parts"],
            json!(["tank", "pipe_left", "pipe_right", "float"])
        );
        let gaps = r["gaps"].as_array().unwrap();
        assert_eq!(gaps.len(), 3, "{gaps:#?}");
        for g in gaps {
            let wide = g["width"][1].as_f64().unwrap();
            assert!((wide - 1e-4).abs() < 1e-9, "{g:#?}");
        }

        let r = run(&mut s, "flow.propose", json!({}));
        let flow = &r["flow"];
        assert_eq!(flow["closed"], true, "{:#?}", flow["problem"]);
        close_to(volume(flow, "fluid_1"), SHELL);
        close_to(volume(flow, "fluid_2"), TUBE);
        let wet = flow["gaps"].as_array().unwrap().iter();
        assert_eq!(wet.filter(|g| g["wet"] == true).count(), 3);
        let r = run(&mut s, "flow.save", json!({}));
        let next = r["next"].as_str().unwrap();
        assert!(next.starts_with("3 gaps"), "{next}");

        // names: the openings called after the space follow it
        for (space, name) in [("fluid_1", "air"), ("fluid_2", "water")] {
            run(&mut s, "flow.space", json!({"space": space, "name": name}));
        }
        let r = run(&mut s, "flow.gap", json!({"state": "close"}));
        assert_eq!(r["to_decide"], 0);
        let flow = &r["flow"];
        assert_eq!(flow["openings"][0]["name"], "air_inlet");
        assert_eq!(flow["openings"][3]["space"], "water");
        close_to(volume(flow, "air"), SHELL);
        close_to(volume(flow, "water"), TUBE);

        // the gap between the halves lets the water into the tank
        let gaps = flow["gaps"].as_array().unwrap();
        let halves = (gaps.iter())
            .position(|g| g["parts"] == json!(["pipe_left", "pipe_right"]))
            .unwrap();
        let r = run(
            &mut s,
            "flow.gap",
            json!({"gaps": [halves], "state": "keep"}),
        );
        let problem = &r["flow"]["problem"];
        assert_eq!(
            (&r["flow"]["closed"], &problem["gap"]),
            (&json!(false), &json!(halves)),
            "{problem:#?}"
        );
        let why = problem["message"].as_str().unwrap();
        assert!(why.contains("air") && why.contains("water"), "{why}");
        assert_eq!(run(&mut s, "prepare.undo", json!({}))["undone"], "flow.gap");

        // what the parts are, beside the space
        let steel = json!({"parts": ["pipe_left", "pipe_right"], "material": "steel"});
        run(&mut s, "flow.solid", steel);
        let r = run(
            &mut s,
            "flow.solid",
            json!({"parts": ["float"], "kind": "porous"}),
        );
        let part = |r: &Value, k: usize, key: &str| r["flow"]["parts"][k][key].clone();
        assert_eq!(part(&r, 1, "material"), "steel");
        assert_eq!(part(&r, 3, "kind"), "porous");

        // both in the model, or one of them
        run(&mut s, "flow.use", json!({"on": true}));
        let both = names(&mut s);
        assert_eq!(
            both[..4],
            ["air_inlet", "air_outlet", "water_inlet", "water_outlet"]
        );
        assert!(both.contains(&"tank_wall".to_string()), "{both:?}");
        run(&mut s, "flow.space", json!({"space": "air", "take": false}));
        assert_eq!(
            names(&mut s),
            [
                "water_inlet",
                "water_outlet",
                "pipe_left_wall",
                "pipe_right_wall"
            ]
        );
        let e = refused(
            &mut s,
            "flow.space",
            json!({"space": "water", "take": false}),
        );
        assert_eq!(e.0, "FLOW003");
        let r = run(&mut s, "flow.save", json!({}));
        assert!(r["next"].as_str().unwrap().starts_with("kofl mesh loose"));

        // the file and a session bring all of it back
        let kept = dir.join("pipe.murmel");
        run(&mut s, "session.save", json!({"path": kept}));
        let flow = run(&mut s, "flow.status", json!({}))["flow"].clone();
        for path in [dir.join("loose_pipe.flow.toml"), kept] {
            let mut t = session();
            let load = path.extension().is_some_and(|e| e == "murmel");
            let tool = if load { "session.load" } else { "mesh.open" };
            run(&mut t, tool, json!({"path": path}));
            assert_eq!(names(&mut t), names(&mut s), "{tool}");
            let there = run(&mut t, "flow.status", json!({}))["flow"].clone();
            for key in ["parts", "inside", "wall_per_part", "used", "closed"] {
                assert_eq!(there[key], flow[key], "{tool} {key}");
            }
            let of = |flow: &Value, list: &str, key: &str| -> Vec<Value> {
                let all = flow[list].as_array().unwrap().iter();
                all.map(|x| x[key].clone()).collect()
            };
            for (list, key) in [
                ("gaps", "state"),
                ("gaps", "wet"),
                ("openings", "name"),
                ("openings", "space"),
                ("spaces", "name"),
                ("spaces", "taken"),
            ] {
                let (a, b) = (of(&there, list, key), of(&flow, list, key));
                assert_eq!(a, b, "{tool} {list} {key}");
            }
            close_to(volume(&there, "water"), TUBE);
            if !load {
                assert_eq!(there["file"]["unsaved_changes"], false);
            }
        }

        // without the pipe there is one space, and what it held is gone
        let r = run(&mut s, "flow.parts", json!({"parts": ["tank"]}));
        assert_eq!(r["removed"], 2, "{r:#?}");
        assert_eq!(r["flow"]["gaps"], json!([]));
        for (tool, input, code) in [
            ("flow.parts", json!({"parts": ["nobody"]}), "FLOW001"),
            ("flow.parts", json!({}), "TOOL002"),
            ("flow.gap", json!({"gaps": [7], "state": "keep"}), "FLOW006"),
            ("flow.gap", json!({"gaps": [0]}), "TOOL002"),
            ("flow.space", json!({"space": "x", "take": true}), "FLOW002"),
            (
                "flow.solid",
                json!({"parts": ["float"], "kind": "fluid"}),
                "FLOW002",
            ),
        ] {
            assert_eq!(
                refused(&mut s, tool, input.clone()).0,
                code,
                "{tool} {input}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant (KoflCraft MD-26): what KoflCraft wrote about each part and
    /// fluid (whether it is meshed, its mesher, its thickness and why) is
    /// still in the file after MurmelCraft changed something else. A mesher
    /// that no longer goes with the kind of its part is open again, since
    /// KoflCraft refuses the pair and the file could not be saved.
    #[test]
    fn the_table_of_regions_is_kept() {
        let (dir, step) = folder("regions", "loose_pipe.step");
        let mut s = session();
        run(&mut s, "mesh.open", json!({"path": step}));
        run(&mut s, "flow.propose", json!({}));
        run(&mut s, "flow.gap", json!({"state": "close"}));
        run(&mut s, "flow.save", json!({}));
        let path = dir.join("loose_pipe.flow.toml");
        let row = "meshed = true\nmesher = \"polyhedral\"\nthickness_mm = 2.0\nnote = \"thick\"";
        let fluid = "\n[[fluid]]\nname = \"fluid_2\"\nmaterial = \"water\"\nmesher = \"polyhedral_layers\"\n";
        let text = std::fs::read_to_string(&path).unwrap();
        let parts = text.matches("meshed = false").count();
        assert_eq!(parts, 4, "{text}");
        let text = text.replace("meshed = false", row) + fluid;
        std::fs::write(&path, text).unwrap();

        let mut s = session();
        run(&mut s, "mesh.open", json!({"path": path}));
        let steel = json!({"parts": ["tank"], "material": "steel"});
        run(&mut s, "flow.solid", steel);
        run(&mut s, "flow.save", json!({}));
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(row).count(), parts, "{text}");
        assert!(text.contains(fluid.trim()), "{text}");

        for (kind, solids) in [("porous", parts), ("fluid", parts - 1)] {
            let float = json!({"parts": ["float"], "kind": kind});
            run(&mut s, "flow.solid", float);
            run(&mut s, "flow.save", json!({}));
            let text = std::fs::read_to_string(&path).unwrap();
            assert_eq!(text.matches("meshed = true").count(), parts);
            assert_eq!(text.matches(row).count(), solids, "{kind}: {text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant (FS-11, FS-15): the air side and the water side of a whole
    /// shell-and-tube heat exchanger come out of the open CAD file at once,
    /// with the air side Gmsh gives (1,166,661 mm³), and the metal's walls
    /// are named after its parts. Breaks when parts that touch are not cut
    /// along their contact.
    #[test]
    fn both_sides_of_a_heat_exchanger() {
        let (dir, step) = folder("exchanger", "SHELL_TUBE_HX.step");
        let mut s = session();
        run(&mut s, "mesh.open", json!({"path": step}));
        let r = run(&mut s, "flow.propose", json!({}));
        let flow = &r["flow"];
        assert_eq!(flow["gaps"], json!([]));
        close_to(volume(flow, "fluid_2"), 1_166_661.0);
        close_to(volume(flow, "fluid_1"), 1_483_856.0);
        run(&mut s, "flow.use", json!({"on": true}));
        let all = names(&mut s);
        assert_eq!(all.len(), 4 + 13, "{all:?}");
        assert!(all.contains(&"housing_wall".to_string()));
        run(&mut s, "flow.parts", json!({"wall_per_part": false}));
        assert_eq!(names(&mut s).len(), 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
