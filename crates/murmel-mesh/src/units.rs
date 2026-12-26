//! The unit of a surface model's numbers. An STL says none, so its numbers
//! are millimetres until you say otherwise (the maintainer's card of
//! 2026-12-26); a STEP file is read in metres; every mesh of the solver
//! is in metres. The model keeps the numbers of its file; the surface
//! file tells KoflCraft and FoehnCraft the unit (`length_unit`).

pub use mesh_core::units::Units;

use crate::Mesh;

/// The metadata key, and the attribute of the surface file, of the unit:
/// `mm`, `cm`, `m` or `in`.
pub const UNIT_KEY: &str = "length_unit";

/// The unit of the coordinates of `mesh`: what it says, else metres for a
/// surface cut from a STEP file and for every mesh that is no surface
/// model, else millimetres.
pub fn unit_of(mesh: &Mesh) -> Units {
    let has = |k: &str| mesh.metadata.contains_key(k);
    if let Some(u) = mesh.metadata.get(UNIT_KEY).and_then(|n| Units::of(n)) {
        u
    } else if !has("step_sha256") && (has("stl_format") || has("murmelcraft_surface")) {
        Units::default()
    } else {
        Units::Metres
    }
}
