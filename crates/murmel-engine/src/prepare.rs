//! Prepare for meshing: the steps that take a CAD model or an STL to a surface
//! KoflCraft can mesh (requirements PM-01 to PM-20,
//! `docs/prepare-for-meshing.md`, `docs/heal-and-problem-zones.md`).
//! A CAD model (a STEP file) starts with its flow space (FS-04, FS-05):
//! what the file holds and how finely its faces are cut ([`crate::step`]);
//! which holes are the openings of its flow space, the space they make
//! ([`crate::flow_space`]);
//! an STL has no such step. Heal comes first otherwise (the maintainer's card of 2026-12-11); its checks
//! wait for KoflCraft's heal module and show the import checks' counts
//! meanwhile. The Patches step is the patch editor
//! ([`crate::patches`]); Edges and Small features are the feature lines
//! of [`crate::features`], computed by the feature-edge crate shared with
//! KoflCraft (PM-07). MurmelCraft does no feature-line detection of its
//! own.

use murmel_mesh::PatchRole;
use serde::Serialize;

use crate::Session;

/// One step of the panel, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// The CAD model and its resolution; only of a STEP file.
    FlowSpace,
    Heal,
    Patches,
    Edges,
    SmallFeatures,
    Check,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::FlowSpace,
        Step::Heal,
        Step::Patches,
        Step::Edges,
        Step::SmallFeatures,
        Step::Check,
    ];

    /// The key of the step in tool inputs and command ids.
    pub fn key(self) -> &'static str {
        match self {
            Step::FlowSpace => "flow_space",
            Step::Heal => "heal",
            Step::Patches => "patches",
            Step::Edges => "edges",
            Step::SmallFeatures => "small_features",
            Step::Check => "check",
        }
    }

    pub fn from_key(k: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|s| s.key() == k)
    }

    /// The step a tool's undo step belongs to (the step bar jumps there
    /// on an undo or a redo).
    pub fn of_tool(tool: &str) -> Step {
        if tool.starts_with("step.") || tool.starts_with("flow.") {
            Step::FlowSpace
        } else if tool.starts_with("heal.") {
            Step::Heal
        } else if tool.starts_with("edge.") {
            Step::Edges
        } else if tool.starts_with("feature.") || tool.starts_with("zone.") {
            Step::SmallFeatures
        } else {
            Step::Patches
        }
    }

    /// The step after this one; Check is the last.
    pub fn next(self) -> Step {
        match self {
            Step::FlowSpace => Step::Heal,
            Step::Heal => Step::Patches,
            Step::Patches => Step::Edges,
            Step::Edges => Step::SmallFeatures,
            Step::SmallFeatures | Step::Check => Step::Check,
        }
    }
}

/// The state a step shows in the step bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Done: nothing left for this step.
    Done,
    /// Needs a look (a yellow !).
    Look,
    /// Stops the mesh (a red ✕).
    Stop,
    /// Not run yet (the step's number).
    Open,
    /// No surface model is open.
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepStatus {
    pub step: Step,
    pub state: State,
}

/// The patches of the model, for the Patches and Check steps.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PatchesStatus {
    pub patches: usize,
    pub facets: usize,
    /// Facets in a patch whose role is unspecified.
    pub without_role: usize,
}

/// The feature lines, for the Edges step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EdgesStatus {
    pub lines: usize,
    pub keep: usize,
    pub relax: usize,
    pub unmarked: usize,
    pub by_hand: usize,
    pub loose_ends: usize,
    /// The cell size of the proposal; `None` while only detected.
    pub cell_size: Option<f64>,
    pub min_size: Option<f64>,
    /// The angle the lines were found with.
    pub strong_deg: f64,
}

/// The small features, for the Small features step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SmallStatus {
    pub features: usize,
    /// Features whose action is stop: the mesh stops there.
    pub stops: usize,
    pub by_hand: usize,
}

/// One check of the Heal step (`docs/heal-and-problem-zones.md`
/// section 3).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HealCheck {
    /// The check's key (`near_equal_points`, `duplicates_and_slivers`,
    /// `winding`, `holes`, `non_manifold`, `loose_pieces`,
    /// `self_intersections`, `almost_planar_openings`).
    pub check: &'static str,
    /// What MurmelCraft's own STL import found for it (the warning's
    /// count), until the crate's heal module counts it; `None` where the
    /// import does not look.
    pub import_count: Option<usize>,
    /// The import warning the count comes from.
    pub import_code: Option<&'static str>,
    /// The options per item, the pre-selected first (the maintainer's
    /// cards of 2026-12-11).
    pub options: &'static [&'static str],
    /// Whether the check works now; false until KoflCraft's heal module.
    pub active: bool,
}

/// The Heal step: its checks, visible but inactive until KoflCraft's
/// heal module (PM-17, PM-18).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HealStatus {
    pub checks: Vec<HealCheck>,
    /// What the checks wait for.
    pub waits_for: &'static str,
    /// The weld tolerance a check would use: a millionth of the model's
    /// size (its bounding box diagonal; card of 2026-12-11).
    pub weld_tolerance: f64,
    /// Whether KoflCraft would refuse the surface as it is (open or not
    /// manifold, by the import checks).
    pub refused: bool,
}

/// The checks of the Heal step, in order, with the import warning each
/// takes its count from.
pub const HEAL_CHECKS: [(&str, Option<&str>, &[&str]); 8] = [
    ("near_equal_points", None, &["weld", "keep_apart"]),
    (
        "duplicates_and_slivers",
        Some("MESH027"),
        &["remove", "keep"],
    ),
    ("winding", Some("MESH024"), &["flip"]),
    (
        "holes",
        Some("MESH022"),
        &[
            "opening_if_planar_else_smooth",
            "fill_flat",
            "fill_smooth",
            "opening",
        ],
    ),
    ("non_manifold", Some("MESH023"), &["split", "remove_fin"]),
    (
        "loose_pieces",
        Some("MESH026"),
        &["keep_if_closed_else_remove", "remove", "keep_as_body"],
    ),
    ("self_intersections", None, &["show_only", "repair"]),
    ("almost_planar_openings", None, &["flatten", "keep"]),
];

/// The first whole number of a warning's message (its count).
fn count_in(message: &str) -> Option<usize> {
    message
        .split(|c: char| !c.is_ascii_digit())
        .find(|w| !w.is_empty())
        .and_then(|w| w.parse().ok())
}

/// The Heal step of a surface model `mesh`.
pub fn heal_status(mesh: &murmel_mesh::Mesh) -> HealStatus {
    let found = |code: &str| mesh.warnings.iter().find(|w| w.code == code);
    let checks = HEAL_CHECKS
        .iter()
        .map(|&(check, code, options)| {
            // inward shells (MESH025) count with the winding
            let mut count = code
                .and_then(found)
                .map(|w| count_in(&w.message).unwrap_or(1));
            if check == "winding" && found("MESH025").is_some() {
                count = Some(count.unwrap_or(0) + 1);
            }
            HealCheck {
                check,
                import_count: code.map(|_| count.unwrap_or(0)),
                import_code: code,
                options,
                active: false,
            }
        })
        .collect();
    let b = mesh.bounds();
    HealStatus {
        checks,
        waits_for: "the heal module of KoflCraft's shared crate mesh-features",
        weld_tolerance: if b.is_empty() {
            0.0
        } else {
            2.0 * b.radius() * 1e-6
        },
        refused: found("MESH022").is_some() || found("MESH023").is_some(),
    }
}

/// The surface file the work is saved in.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileStatus {
    /// The file last written, or the one the model was opened from.
    pub path: Option<std::path::PathBuf>,
    /// The format written (`murmelcraft_surface`, `koflcraft.flow-space`).
    pub format: &'static str,
    /// Edits since the file was written or the model opened.
    pub unsaved_changes: bool,
}

/// Everything the panel shows, as `prepare.status` gives it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// Whether a surface model the panel works on is open.
    pub surface: bool,
    /// The steps of this model, in order (an STL has no flow space step).
    pub steps: Vec<StepStatus>,
    /// The CAD model of a STEP file and its resolution.
    pub step_file: Option<murmel_mesh::step::StepFacts>,
    /// The openings marked in it and the flow space they make.
    pub flow: Option<crate::flow_space::FlowFacts>,
    pub heal: Option<HealStatus>,
    pub patches: Option<PatchesStatus>,
    pub edges: Option<EdgesStatus>,
    pub small: Option<SmallStatus>,
    pub file: FileStatus,
    pub undo: usize,
    pub redo: usize,
    /// The tool the next undo takes back, and the step it belongs to.
    pub undo_step: Option<Step>,
    pub redo_step: Option<Step>,
}

impl Status {
    pub fn state(&self, step: Step) -> State {
        self.steps
            .iter()
            .find(|s| s.step == step)
            .map_or(State::None, |s| s.state)
    }
}

/// The state of every step, the patches and the file of the open model.
pub fn status(s: &Session) -> Status {
    let surface = s.mesh.as_ref().is_some_and(crate::patches::editable);
    let patches = surface.then(|| s.patch_table()).flatten().map(|(t, _)| {
        let counts = t.counts();
        let without_role = t
            .patches
            .iter()
            .zip(&counts)
            .filter(|(p, _)| p.role == PatchRole::Unspecified)
            .map(|(_, n)| *n)
            .sum();
        PatchesStatus {
            patches: t.patches.len(),
            facets: t.facet_patch.len(),
            without_role,
        }
    });
    let editor = s.patches.as_ref().filter(|_| surface);
    let opened_from = s
        .mesh
        .as_ref()
        .filter(|m| surface && m.mesh.metadata.contains_key("murmelcraft_surface"))
        .map(|m| m.path.clone());
    let features = editor.and_then(|e| e.features()).or_else(|| {
        s.mesh
            .as_ref()
            .filter(|_| surface && editor.is_none())
            .and_then(|m| m.mesh.features.as_ref())
    });
    let (edges, small) = match features {
        None => (None, None),
        Some(f) => feature_status(f),
    };
    let mut file = FileStatus {
        path: editor.and_then(|e| e.saved_to.clone()).or(opened_from),
        format: if features.is_some() {
            murmel_mesh::surface_file::VERSION_LINES
        } else {
            murmel_mesh::surface_file::VERSION
        },
        unsaved_changes: editor.is_some_and(|e| e.unsaved()),
    };
    let model = s.step_model().filter(|_| surface);
    let step_file = model.map(|m| m.facts());
    let flow = model.and_then(|_| s.flow_facts());
    // The openings of a CAD part and all it names are kept in the flow
    // space file (the maintainer's card 11 of 2026-12-23).
    if let Some(f) = flow.as_ref().filter(|f| !f.openings.is_empty()) {
        file = FileStatus {
            path: f.file.path.clone(),
            format: murmel_mesh::flow_space::FORMAT,
            unsaved_changes: f.file.unsaved_changes,
        };
    }
    let flow_state = match model {
        None => State::None,
        Some(m) if !m.missing().is_empty() || !m.coarser().is_empty() => State::Look,
        // openings are marked, and the part is still what the later steps see
        Some(_)
            if flow
                .as_ref()
                .is_some_and(|f| !f.openings.is_empty() && !f.used) =>
        {
            State::Look
        }
        Some(_) => State::Done,
    };
    let heal = s
        .mesh
        .as_ref()
        .filter(|_| surface)
        .map(|m| heal_status(&m.mesh));
    let heal_state = match &heal {
        None => State::None,
        Some(h) if h.refused => State::Stop,
        Some(h) if h.checks.iter().any(|c| c.import_count.unwrap_or(0) > 0) => State::Look,
        Some(_) => State::Done,
    };
    let patch_state = match &patches {
        None => State::None,
        Some(p) if p.without_role > 0 => State::Look,
        Some(_) => State::Done,
    };
    let edge_state = match (&edges, surface) {
        (_, false) => State::None,
        (None, true) => State::Open,
        (Some(e), true) if e.cell_size.is_none() || e.unmarked > 0 => State::Look,
        (Some(_), true) => State::Done,
    };
    let small_state = match (&small, surface) {
        (_, false) => State::None,
        (None, true) => State::Open,
        (Some(x), true) if x.stops > 0 => State::Stop,
        (Some(_), true) => State::Done,
    };
    let check = if !surface {
        State::None
    } else if small_state == State::Stop || heal_state == State::Stop {
        State::Stop
    } else if heal_state == State::Done
        && patch_state == State::Done
        && edge_state == State::Done
        && small_state == State::Done
        && file.path.is_some()
        && !file.unsaved_changes
    {
        State::Done
    } else {
        State::Look
    };
    let first = step_file.is_some().then_some(StepStatus {
        step: Step::FlowSpace,
        state: flow_state,
    });
    let mut steps: Vec<StepStatus> = first.into_iter().collect();
    steps.extend([
        StepStatus {
            step: Step::Heal,
            state: heal_state,
        },
        StepStatus {
            step: Step::Patches,
            state: patch_state,
        },
        StepStatus {
            step: Step::Edges,
            state: edge_state,
        },
        StepStatus {
            step: Step::SmallFeatures,
            state: small_state,
        },
        StepStatus {
            step: Step::Check,
            state: check,
        },
    ]);
    Status {
        surface,
        steps,
        step_file,
        flow,
        heal,
        patches,
        edges,
        small,
        file,
        undo: editor.map_or(0, |e| e.undo_steps().len()),
        redo: editor.map_or(0, |e| e.redo_steps().len()),
        undo_step: editor.and_then(|e| e.undo_steps().last().map(|t| Step::of_tool(t))),
        redo_step: editor.and_then(|e| e.redo_steps().last().map(|t| Step::of_tool(t))),
    }
}

/// The counts of the Edges and Small features steps of stored lines.
fn feature_status(
    f: &murmel_mesh::surface_file::FeatureLines,
) -> (Option<EdgesStatus>, Option<SmallStatus>) {
    let settings = crate::features::settings_of(Some(f)).unwrap_or_default();
    let count = |c: i8| f.class.iter().filter(|&&k| k == c).count();
    let loose = crate::features::loose_ends(f)
        .iter()
        .flatten()
        .filter(|&&l| l)
        .count();
    let edges = EdgesStatus {
        lines: f.lines.len(),
        keep: count(1),
        relax: count(2),
        unmarked: count(0),
        by_hand: f.origin.iter().filter(|&&o| o == 1).count(),
        loose_ends: loose,
        cell_size: settings.cell_size,
        min_size: settings.min_size,
        strong_deg: settings.detect.strong_deg,
    };
    let small = settings.cell_size.map(|_| {
        let list = crate::features::small_of(Some(f)).unwrap_or_default();
        SmallStatus {
            features: list.len(),
            stops: list
                .iter()
                .filter(|x| x.feature.action == mesh_features::Action::Stop)
                .count(),
            by_hand: list.iter().filter(|x| x.by_hand).count(),
        }
    });
    (Some(edges), small)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: step keys round-trip and Next walks the steps in order
    /// to Check. Breaks if a step is renamed in one place only (a
    /// command id or tool input would then name no step). The tool tests
    /// use the keys through JSON; this checks the table itself.
    #[test]
    fn steps_have_keys_and_an_order() {
        for s in Step::ALL {
            assert_eq!(Step::from_key(s.key()), Some(s));
        }
        assert_eq!(Step::ALL[..2], [Step::FlowSpace, Step::Heal]);
        assert_eq!(Step::FlowSpace.next(), Step::Heal);
        assert_eq!(Step::Heal.next(), Step::Patches);
        assert_eq!(Step::Patches.next(), Step::Edges);
        assert_eq!(Step::SmallFeatures.next(), Step::Check);
        assert_eq!(Step::Check.next(), Step::Check);
        assert_eq!(Step::of_tool(crate::step::TOOL), Step::FlowSpace);
        assert_eq!(Step::of_tool("edge.set"), Step::Edges);
        assert_eq!(Step::of_tool("feature.small"), Step::SmallFeatures);
        assert_eq!(Step::of_tool("patch.rest"), Step::Patches);
    }

    /// Invariant: with no surface model every step says None and the
    /// file has no path. Breaks if the status reads a volume mesh's
    /// patches as work to prepare.
    #[test]
    fn no_model_no_steps() {
        let st = status(&Session::new(crate::theme::Tokens::builtin().unwrap()));
        assert!(!st.surface);
        assert!(st.steps.iter().all(|s| s.state == State::None));
        assert!(st.file.path.is_none() && st.patches.is_none());
    }
}
