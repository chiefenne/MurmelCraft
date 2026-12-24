//! The Connect tool of the Blocking editor, stage M4 "Connect" (plan
//! "Manual mesh blocking editor", Final design, Interaction): a click
//! picks an outside face, a click on a second face builds the block that
//! connects them (a bridge between two faces apart, a block in the corner
//! between two faces that share an edge), a second click on the same face
//! fills the closed gap behind it (a gap whose twelve edges are all block
//! edges), and Shift + click welds the first face onto the second in one
//! edit (BE-26).
//!
//! Every way is the shared crate's ([`mesh_blocking::build::connect`],
//! KoflCraft BS-41): it answers the file a step makes and the editor
//! takes it as one step of its history (BE-02: MurmelCraft writes no
//! block maths). The first face is the selected outside face, so the
//! selection, Esc and the tools' inputs carry it.

use mesh_blocking::build::{self as kb};
use murmel_mesh::MeshError;
use serde::Serialize;

use super::build::{Grow, Preview, refused};
use super::{Blocking, Pick, err};

/// What a connecting block is (the crate's).
pub use mesh_blocking::build::Joint;

/// What a click on the face under the pointer would do with the Connect
/// tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Pick it as the first face (a closed gap behind it shows too).
    Pick,
    /// Fill the closed gap behind it (the first face clicked again).
    Fill,
    /// Build a bridge from the first face to it.
    Bridge,
    /// Build the block in the corner between the first face and it.
    Corner,
    /// Fill the closed gap between the first face and it.
    Gap,
    /// Weld the first face onto it (Shift).
    Weld,
    /// Nothing: the crate refuses, for the reason given.
    Refused,
}

impl From<Joint> for Action {
    fn from(j: Joint) -> Self {
        match j {
            Joint::Bridge => Action::Bridge,
            Joint::Corner => Action::Corner,
            Joint::Gap => Action::Gap,
        }
    }
}

impl Blocking {
    /// The Connect tool's first face: the first selected face that is an
    /// outside face, wound as its block has it.
    pub fn first_face(&self) -> Option<[usize; 4]> {
        self.selection.iter().find_map(|p| match p {
            Pick::Face(k) => self.outside_face(*k),
            _ => None,
        })
    }

    /// Pick the outside face `face` as the Connect tool's first face (the
    /// selection becomes that face).
    pub fn pick_first(&mut self, face: [usize; 4]) {
        self.selection = vec![Pick::Face(mesh_blocking::model::face_key(face))];
        self.touch();
    }

    /// The far corners of the closed gap behind the outside face `face`,
    /// across from its corners in order (the crate's `gap_behind`).
    pub fn gap_behind(&self, face: [usize; 4]) -> Option<[usize; 4]> {
        kb::gap_behind(&self.file, face)
    }

    /// The block that connects the outside faces `a` and `b` (the crate's
    /// `connect`): a bridge between faces apart, a block in the corner
    /// between faces that share an edge. One step; the block becomes the
    /// selection.
    pub fn connect_faces(
        &mut self,
        a: [usize; 4],
        b: [usize; 4],
    ) -> Result<(Grow, Joint), MeshError> {
        let base = self.light();
        let walls = self.walls.clone();
        let (built, joint) = kb::connect(&base, &walls, a, b, self.look.cells).map_err(refused)?;
        Ok((self.built("block.connect", built), joint))
    }

    /// Fill the closed gap behind the outside face `face` with one block
    /// (the crate's `fill_gap`). One step; the block becomes the
    /// selection.
    pub fn fill_gap(&mut self, face: [usize; 4]) -> Result<Grow, MeshError> {
        let base = self.light();
        let walls = self.walls.clone();
        let built = kb::fill_gap(&base, &walls, face, self.look.cells).map_err(refused)?;
        Ok(self.built("block.fill_gap", built))
    }

    /// Weld the outside face `from` onto the outside face `onto` in one
    /// edit (the crate's `weld_faces`): `from`'s corners go, so the
    /// corners after them are numbered down and the selection clears.
    /// One step.
    pub fn weld_faces(&mut self, from: [usize; 4], onto: [usize; 4]) -> Result<usize, MeshError> {
        let base = self.light();
        let built = kb::weld_faces(&base, from, onto).map_err(refused)?;
        let gone = base.vertices.len() - built.file.vertices.len();
        self.take("block.weld_faces", built.file);
        self.selection.clear();
        self.touch();
        Ok(gone)
    }

    /// What a click on the outside face `face` would do with the Connect
    /// tool, `weld` with Shift held, and what it would build: drawn over
    /// the view before the click.
    pub fn connect_preview(&self, face: [usize; 4], weld: bool) -> Preview {
        let first = self.first_face();
        let quad =
            |f: [usize; 4]| f.map(|v| self.file.vertices.get(v).copied().unwrap_or_default());
        let same = first.is_some_and(|f| {
            mesh_blocking::model::face_key(f) == mesh_blocking::model::face_key(face)
        });
        let gap_block = |f: [usize; 4]| {
            kb::fill_gap(&self.file, &self.walls, f, self.look.cells)
                .ok()
                .and_then(|b| b.blocks.first().map(|&k| kb::block_quads(&b.file, k)))
        };
        let (action, quads, refusal) = match first {
            None => (
                Action::Pick,
                gap_block(face).unwrap_or_else(|| vec![quad(face)]),
                None,
            ),
            Some(f) if same => match gap_block(f) {
                Some(q) => (Action::Fill, q, None),
                None => (
                    Action::Refused,
                    vec![quad(face)],
                    Some("no closed gap lies behind this face: click a second face".to_string()),
                ),
            },
            Some(f) if weld => match kb::weld_faces(&self.file, f, face) {
                Ok(_) => (Action::Weld, vec![quad(f), quad(face)], None),
                Err(e) => (Action::Refused, vec![quad(face)], Some(e.message)),
            },
            Some(f) => match kb::connect(&self.file, &self.walls, f, face, self.look.cells) {
                Ok((b, joint)) => (
                    joint.into(),
                    b.blocks
                        .first()
                        .map(|&k| kb::block_quads(&b.file, k))
                        .unwrap_or_default(),
                    None,
                ),
                Err(e) => (Action::Refused, vec![quad(face)], Some(e.message)),
            },
        };
        Preview::Connect {
            face,
            first,
            action,
            quads,
            refused: refusal,
        }
    }
}

/// What a Connect click did, for the tools' answers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Connected {
    /// `pick`, `fill`, `bridge`, `corner`, `gap` or `weld`.
    pub action: Action,
    /// The face picked first (for `pick`: the face clicked).
    pub first: Option<[usize; 4]>,
    /// The far corners of the closed gap behind the face picked, if one
    /// lies there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<[usize; 4]>,
    /// What was built (none for a pick or a weld).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub built: Option<Grow>,
    /// The corners a weld removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub welded: Option<usize>,
}

impl Blocking {
    /// A click of the Connect tool on the outside face `face` (`weld`:
    /// Shift held): with no first face it is picked; on the first face
    /// again the closed gap behind it is filled; on another face the
    /// connecting block is built, or with `weld` the first face is welded
    /// onto it.
    pub fn connect_click(&mut self, face: [usize; 4], weld: bool) -> Result<Connected, MeshError> {
        let key = mesh_blocking::model::face_key;
        match self.first_face() {
            None => {
                self.pick_first(face);
                Ok(Connected {
                    action: Action::Pick,
                    first: Some(face),
                    gap: self.gap_behind(face),
                    built: None,
                    welded: None,
                })
            }
            Some(f) if key(f) == key(face) => {
                if self.gap_behind(f).is_none() {
                    return Err(err(
                        "BLOCKING007",
                        "no closed gap lies behind this face: click a second face to connect it with",
                    ));
                }
                let g = self.fill_gap(f)?;
                Ok(Connected {
                    action: Action::Fill,
                    first: Some(f),
                    gap: None,
                    built: Some(g),
                    welded: None,
                })
            }
            Some(f) if weld => {
                let gone = self.weld_faces(f, face)?;
                Ok(Connected {
                    action: Action::Weld,
                    first: Some(f),
                    gap: None,
                    built: None,
                    welded: Some(gone),
                })
            }
            Some(f) => {
                let (g, joint) = self.connect_faces(f, face)?;
                Ok(Connected {
                    action: joint.into(),
                    first: Some(f),
                    gap: None,
                    built: Some(g),
                    welded: None,
                })
            }
        }
    }
}
