//! The geometries drawn with the results (plan "Geometries,
//! transparency and surface values", the maintainer's cards of
//! 2026-12-01).
//!
//! - The scene has two groups: the **geometry** (what you look at: the
//!   case's mesh, `geometry:case`, which the tools also call `mesh`) and
//!   the **results** drawn from the case's fields (slices, iso-surfaces,
//!   arrows, streamlines, parcels, devices).
//! - The case geometry has an eye of its own ([`Geometry::shown`]):
//!   hidden, it draws no faces and no edges, but its cells still give
//!   the results, so a slice stays where it is. Hiding a zone or a cell
//!   type still leaves its cells out of the results, as before.
//! - Its look ([`Geometry::look`]) is faces (as the render mode says) or
//!   its faint outline. The first time results show, the geometry takes
//!   the look results want (`Display::mesh_look`, by default the
//!   outline; a view default) **once**; from then on only you change it
//!   (card 2: "turn once"), also when the results go away again.

use serde::{Deserialize, Serialize};

use crate::extract::MeshLook;

/// The id of the case's geometry (`geometry:case`; `mesh` names it too).
pub const CASE: &str = "case";

/// How the case's geometry is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// Whether its faces and edges are drawn (its eye in the tree).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shown: bool,
    /// Its look: faces as the render mode says, or the faint outline.
    #[serde(default = "faces")]
    pub look: MeshLook,
    /// Whether the look was set: by the first results shown or by you.
    /// Until then, results showing draw the geometry in
    /// `Display::mesh_look`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub switched: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            shown: true,
            look: MeshLook::Faces,
            switched: false,
        }
    }
}

impl Geometry {
    /// The look drawn now, while results show (`results`) or not, with
    /// `on_results` the look results ask for.
    pub fn look_now(&self, results: bool, on_results: MeshLook) -> MeshLook {
        if !self.switched && results {
            on_results
        } else {
            self.look
        }
    }

    /// Take the look results ask for, once (the first time results
    /// show). True when it changed something.
    pub fn switch_for_results(&mut self, results: bool, on_results: MeshLook) -> bool {
        if self.switched || !results {
            return false;
        }
        self.look = on_results;
        self.switched = true;
        true
    }
}

fn yes() -> bool {
    true
}

fn faces() -> MeshLook {
    MeshLook::Faces
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant (card 2, "turn once"): results showing for the first
    /// time switch the look, and nothing switches it back afterwards.
    #[test]
    fn the_first_results_switch_the_look_once() {
        let mut g = Geometry::default();
        assert_eq!(g.look_now(false, MeshLook::Outline), MeshLook::Faces);
        assert_eq!(g.look_now(true, MeshLook::Outline), MeshLook::Outline);
        assert!(g.switch_for_results(true, MeshLook::Outline));
        assert_eq!(g.look_now(false, MeshLook::Outline), MeshLook::Outline);
        g.look = MeshLook::Faces;
        assert!(!g.switch_for_results(true, MeshLook::Outline));
        assert_eq!(g.look_now(true, MeshLook::Outline), MeshLook::Faces);
    }

    /// Invariant: a default geometry writes nothing but its look, and
    /// reads back the same.
    #[test]
    fn geometry_round_trips_through_json() {
        let g = Geometry::default();
        let s = serde_json::to_string(&g).unwrap();
        assert_eq!(s, r#"{"look":"faces"}"#);
        assert_eq!(serde_json::from_str::<Geometry>(&s).unwrap(), g);
        let hidden = Geometry {
            shown: false,
            look: MeshLook::Outline,
            switched: true,
        };
        let s = serde_json::to_string(&hidden).unwrap();
        assert_eq!(serde_json::from_str::<Geometry>(&s).unwrap(), hidden);
    }
}
