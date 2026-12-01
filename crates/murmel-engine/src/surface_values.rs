//! Surface values (plan "Geometries, transparency and surface values",
//! stage 3; cards 8 and 9 of 2026-12-01): the field shown, painted on
//! the boundary patches chosen (all of them unless named), as a result
//! of its own. It draws while the geometry is see-through, its outline
//! or hidden, takes the file's own boundary values where it has them
//! (wall temperature, y+, wall shear, heat flux: the field's boundary
//! twin, [`crate::field::FieldValues::flat`]) and the wall cell's value
//! elsewhere, in the field's style and on its colour bar. It sits a
//! hair outside the geometry's faces, so the two never fight in depth.
//! An overview holds the whole boundary and its fields, so it draws
//! there too with nothing more to read.

use murmel_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// The most surface values at once.
pub const MAX_SURFACES: usize = 8;

/// One surface values result (`surface:<n>`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceValues {
    /// The patches painted, by name; empty: every patch (card 8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl Default for SurfaceValues {
    fn default() -> Self {
        SurfaceValues {
            patches: Vec::new(),
            enabled: true,
        }
    }
}

fn yes() -> bool {
    true
}

impl SurfaceValues {
    /// Whether patch `p` of `mesh` is painted.
    pub fn keeps(&self, mesh: &Mesh, p: u32) -> bool {
        self.patches.is_empty()
            || mesh
                .patches
                .get(p as usize)
                .is_some_and(|patch| self.patches.contains(&patch.name))
    }

    /// The patch names `mesh` does not have.
    pub fn missing(&self, mesh: &Mesh) -> Vec<String> {
        self.patches
            .iter()
            .filter(|n| !mesh.patches.iter().any(|p| p.name == **n))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a surface values result of every patch writes nothing
    /// but `{}` and reads back the same; its patches read back in order.
    #[test]
    fn surface_values_round_trip_through_json() {
        let s = SurfaceValues::default();
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"enabled":true}"#);
        let w = SurfaceValues {
            patches: vec!["wall".into(), "inlet".into()],
            enabled: false,
        };
        let back: SurfaceValues =
            serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        assert_eq!(back, w);
        assert_eq!(
            serde_json::from_str::<SurfaceValues>("{}").unwrap(),
            SurfaceValues::default()
        );
    }
}
