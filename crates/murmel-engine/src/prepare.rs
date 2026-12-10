//! Prepare for meshing: the four steps that take an STL to a surface
//! KoflCraft can mesh (requirements PM-01 to PM-13,
//! `docs/prepare-for-meshing.md`). The Patches step is the patch editor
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
    Patches,
    Edges,
    SmallFeatures,
    Check,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Patches, Step::Edges, Step::SmallFeatures, Step::Check];

    /// The key of the step in tool inputs and command ids.
    pub fn key(self) -> &'static str {
        match self {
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
        if tool.starts_with("edge.") {
            Step::Edges
        } else if tool.starts_with("feature.") {
            Step::SmallFeatures
        } else {
            Step::Patches
        }
    }

    /// The step after this one; Check is the last.
    pub fn next(self) -> Step {
        match self {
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

/// The surface file the work is saved in.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileStatus {
    /// The file last written, or the one the model was opened from.
    pub path: Option<std::path::PathBuf>,
    /// The format written (`murmelcraft_surface`).
    pub format: &'static str,
    /// Edits since the file was written or the model opened.
    pub unsaved_changes: bool,
}

/// Everything the panel shows, as `prepare.status` gives it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// Whether a surface model the panel works on is open.
    pub surface: bool,
    pub steps: Vec<StepStatus>,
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
    let file = FileStatus {
        path: editor.and_then(|e| e.saved_to.clone()).or(opened_from),
        format: if features.is_some() {
            murmel_mesh::surface_file::VERSION_LINES
        } else {
            murmel_mesh::surface_file::VERSION
        },
        unsaved_changes: editor.is_some_and(|e| e.unsaved()),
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
    } else if small_state == State::Stop {
        State::Stop
    } else if patch_state == State::Done
        && edge_state == State::Done
        && small_state == State::Done
        && file.path.is_some()
        && !file.unsaved_changes
    {
        State::Done
    } else {
        State::Look
    };
    Status {
        surface,
        steps: vec![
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
        ],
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
        assert_eq!(Step::Patches.next(), Step::Edges);
        assert_eq!(Step::SmallFeatures.next(), Step::Check);
        assert_eq!(Step::Check.next(), Step::Check);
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
