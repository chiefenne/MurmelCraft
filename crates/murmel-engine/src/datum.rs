//! Datum surfaces (plan "Geometries, transparency and surface values",
//! stage 6; card 7 of 2026-12-01: the user's "datum cut"): the field
//! drawn on a shape, the way a slice draws it on a plane, or on a
//! geometry added beside the case.
//!
//! A box, sphere or cylinder is cut through the cells' tetrahedra where
//! its signed distance ([`crate::cutout::Cutout::distance`]) is zero, by
//! the marching tetrahedra slices and iso-surfaces use, so its values
//! match theirs. On an added geometry (`geometry:<n>`) each of its
//! points takes the field of the case's cell holding it, as a probe
//! does; points outside the case have no value.

use serde::{Deserialize, Serialize};

use crate::cutout::{Cutout, Shape};

/// The most datum surfaces at once.
pub const MAX_DATUMS: usize = 8;

/// One datum surface (`datum:<n>`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Datum {
    pub shape: Shape,
    /// The shape's centre, size and axis, as a cutout's.
    pub centre: [f64; 3],
    pub size: [f64; 3],
    #[serde(default = "z_axis")]
    pub axis: [f64; 3],
    /// On added geometry `geometry:<n>` (counted from 1) instead of the
    /// shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<u32>,
    /// Its eye.
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn z_axis() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn yes() -> bool {
    true
}

impl Datum {
    /// A datum surface of `shape` at `centre` of `size`.
    pub fn new(shape: Shape, centre: [f64; 3], size: [f64; 3]) -> Datum {
        Datum {
            shape,
            centre,
            size,
            axis: z_axis(),
            geometry: None,
            enabled: true,
        }
    }

    /// Its shape, as a cutout of the same place and size has it (for the
    /// distance, the frame and the box).
    pub fn shape_of(&self) -> Cutout {
        let mut c = Cutout::new(self.shape, self.centre, self.size);
        c.axis = self.axis;
        c
    }

    /// The index in `Display::added` of the geometry it lies on.
    pub fn added(&self) -> Option<usize> {
        self.geometry.and_then(|n| (n as usize).checked_sub(1))
    }

    /// What is wrong with its shape, if anything (one on a geometry
    /// leaves its shape unused).
    pub fn problem(&self) -> Option<&'static str> {
        match self.geometry {
            Some(0) => Some("its geometry is counted from 1"),
            Some(_) => None,
            None => self.shape_of().problem(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a datum on a shape writes no geometry and reads back
    /// the same; one on a geometry names it from 1 (`geometry:1` is
    /// index 0) and its shape is not checked; geometry 0 is refused.
    /// Breaks if the counting or the file form change.
    #[test]
    fn datum_names_its_geometry_from_one() {
        let d = Datum::new(Shape::Sphere, [0.0; 3], [2.0; 3]);
        let j = serde_json::to_string(&d).unwrap();
        assert!(!j.contains("geometry"), "{j}");
        assert_eq!(serde_json::from_str::<Datum>(&j).unwrap(), d);
        let mut g = Datum::new(Shape::Box, [0.0; 3], [0.0; 3]);
        assert!(g.problem().is_some());
        g.geometry = Some(1);
        assert_eq!(g.added(), Some(0));
        assert!(g.problem().is_none());
        g.geometry = Some(0);
        assert!(g.problem().is_some());
    }
}
