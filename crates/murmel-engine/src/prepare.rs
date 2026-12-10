//! Prepare for meshing: the four steps that take an STL to a surface
//! KoflCraft can mesh (requirements PM-01 to PM-13,
//! `docs/prepare-for-meshing.md`). The Patches step is the patch editor
//! ([`crate::patches`]); Edges and Small features arrive with the
//! feature-edge crate shared with KoflCraft (PM-07), so until then their
//! state is [`State::Waits`]. MurmelCraft does no feature-line detection
//! of its own.

use murmel_mesh::PatchRole;
use serde::Serialize;

use crate::Session;

/// What a step's state says until the shared crate is there.
pub const WAITS: &str = "arrives with the feature-edge crate shared with KoflCraft";

/// The format of the surface file written today (1.1 comes with the
/// shared crate, PM-04).
pub const FORMAT: &str = murmel_mesh::surface_file::VERSION;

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

    /// Whether the step works before the shared crate.
    pub fn ready(self) -> bool {
        matches!(self, Step::Patches | Step::Check)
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
    /// Not there yet: waits for the shared crate.
    Waits,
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
    pub file: FileStatus,
    pub undo: usize,
    pub redo: usize,
    /// What the waiting steps wait for.
    pub waits_for: &'static str,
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
    let file = FileStatus {
        path: editor.and_then(|e| e.saved_to.clone()).or(opened_from),
        format: FORMAT,
        unsaved_changes: editor.is_some_and(|e| e.unsaved()),
    };
    let patch_state = match &patches {
        None => State::None,
        Some(p) if p.without_role > 0 => State::Look,
        Some(_) => State::Done,
    };
    let check = if !surface {
        State::None
    } else if patch_state == State::Done && file.path.is_some() && !file.unsaved_changes {
        State::Done
    } else {
        State::Look
    };
    let waits = if surface { State::Waits } else { State::None };
    Status {
        surface,
        steps: vec![
            StepStatus {
                step: Step::Patches,
                state: patch_state,
            },
            StepStatus {
                step: Step::Edges,
                state: waits,
            },
            StepStatus {
                step: Step::SmallFeatures,
                state: waits,
            },
            StepStatus {
                step: Step::Check,
                state: check,
            },
        ],
        patches,
        file,
        undo: editor.map_or(0, |e| e.undo_steps().len()),
        redo: editor.map_or(0, |e| e.redo_steps().len()),
        waits_for: WAITS,
    }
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
        assert!(Step::Patches.ready() && Step::Check.ready());
        assert!(!Step::Edges.ready() && !Step::SmallFeatures.ready());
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
