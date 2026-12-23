//! The flow space of CAD parts as a surface model, and reader for the file
//! that keeps the choices behind it (`housing.flow.toml`; requirements
//! FS-09 to FS-16, FS-18). The search for the openings, the caps, the ducts and
//! the file itself are KoflCraft's crate `mesh-flow`, so both programs make
//! the same flow space of the same file.
//!
//! A flow space file names the STEP file beside it. It opens as the flow
//! space it makes: a surface model like a STEP file ([`crate::step`]) whose
//! CAD faces are those the fluid touches, turned round, the caps of the
//! openings and the walls of their ducts, one patch per opening and named
//! wall. Several parts are joined where they touch, and the spaces between
//! them (the air side and the water side of a heat exchanger) are bodies of
//! that one model, each by its name. The STEP file's own model stays with it ([`Taken`]), so the
//! choices can be changed. Where they make no flow space (a hole is open
//! and not marked) the part opens instead, its choices with it, and the
//! warning `MESH036` says why. A file that cannot be read, or whose STEP
//! file is missing or has changed, is refused (`MESH035`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use mesh_flow::file::{FORMAT, SUFFIX, WALL, clean_name, duct_name, free_name, wall_name};
pub use mesh_flow::{
    Domain, FlowFile, Found, Gap, GapChoice, GapState, Kind, Leak, Marked, NamedWall, Opening,
    Openings, Part, Rank, Refusal, Rim, Role, Solid, Source, SourceFile, Vec3, gaps, propose,
    shown_solids, solid_parts, solids,
};
use mesh_step::step::StepBrep;

use crate::step::{Resolution, StepModel};
use crate::{FileHash, Mesh, MeshError, Patch, PatchRole};

/// The metadata key of a flow space: the parts it was taken out of. Its
/// facets are not those of the STEP file, so no patch map fits.
pub const PART_KEY: &str = "step_flow_space";

/// The CAD part a flow space was taken out of.
#[derive(Clone, Debug)]
pub struct Taken {
    /// The STEP file's own model.
    pub part: Arc<StepBrep>,
    /// Where every CAD face of the flow space comes from.
    pub source: Vec<Source>,
    /// The points of every CAD edge of the part's file, as
    /// [`StepModel::edge_lines`] of it.
    pub lines: Arc<Vec<Vec<[f64; 3]>>>,
}

/// Parts joined and ready to look for openings.
pub struct PartBox(pub Part);

impl std::fmt::Debug for PartBox {
    // without its triangles
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Part({:?})", self.0.name())
    }
}

/// Whether `path` names a flow space file, by its ending (`.flow.toml`).
pub fn is_flow_space(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().ends_with(SUFFIX))
}

/// The name of the flow space file of the STEP file `step`.
pub fn file_name_for(step: &str) -> String {
    let stem = step.rsplit_once('.').map_or(step, |(stem, _)| stem);
    format!("{stem}{SUFFIX}")
}

/// The patch role an opening's role is.
pub fn patch_role(role: Role) -> PatchRole {
    match role {
        Role::Inlet => PatchRole::Inlet,
        Role::Outlet => PatchRole::Outlet,
        Role::Wall => PatchRole::Wall,
        Role::Symmetry => PatchRole::Symmetry,
    }
}

/// The role of a flow space file a patch role is; `None` for those it does
/// not have.
pub fn flow_role(role: PatchRole) -> Option<Role> {
    match role {
        PatchRole::Inlet => Some(Role::Inlet),
        PatchRole::Outlet => Some(Role::Outlet),
        PatchRole::Wall => Some(Role::Wall),
        PatchRole::Symmetry => Some(Role::Symmetry),
        PatchRole::Interface | PatchRole::Unspecified => None,
    }
}

/// The flow space `domain` as a surface model, its faces cut at
/// `resolution`: `mesh` is the open model of the same STEP file (the parts or
/// a flow space of them), which gives the file, its hash and its metadata,
/// and `parts` are the names of the solids it was taken out of.
pub fn take(
    mesh: &Mesh,
    domain: Domain,
    parts: &[String],
    resolution: Resolution,
) -> Result<Mesh, MeshError> {
    let model = step_of(mesh)?;
    let part = model
        .taken
        .as_ref()
        .map_or_else(|| model.brep.clone(), |t| t.part.clone());
    let lines = model.part_lines().clone();
    let Domain {
        space,
        patches,
        patch_of,
        gaps: _,
    } = domain;
    let mut metadata = mesh.metadata.clone();
    metadata.remove(crate::surface_file::COLORS_KEY);
    metadata.insert(PART_KEY.into(), parts.join(", "));
    let mut out = crate::step::cut(Arc::new(space.brep), resolution, metadata)?;
    out.files = mesh.files.clone();
    out.file_blake3 = mesh.file_blake3.clone();
    let patches = patches
        .into_iter()
        .map(|p| Patch::new(p.name, patch_role(p.role)))
        .collect();
    if let Some(step) = out.step.as_mut().and_then(Arc::get_mut) {
        step.taken = Some(Arc::new(Taken {
            part,
            source: space.source,
            lines,
        }));
        let of = step
            .facet_face
            .iter()
            .map(|&f| patch_of.get(f as usize).map_or(0, |&p| p as u32))
            .collect();
        out.set_patches(patches, of);
    }
    Ok(out)
}

/// The part again, whose flow space `mesh` is, as its STEP file has it.
pub fn part_again(mesh: &Mesh, resolution: Resolution) -> Result<Mesh, MeshError> {
    let model = step_of(mesh)?;
    let part = model
        .taken
        .as_ref()
        .map_or_else(|| model.brep.clone(), |t| t.part.clone());
    let mut metadata = mesh.metadata.clone();
    metadata.remove(PART_KEY);
    let mut out = crate::step::cut(part, resolution, metadata)?;
    out.files = mesh.files.clone();
    out.file_blake3 = mesh.file_blake3.clone();
    Ok(out)
}

fn step_of(mesh: &Mesh) -> Result<&Arc<StepModel>, MeshError> {
    mesh.step.as_ref().ok_or_else(|| {
        MeshError::new(
            "MESH034",
            "a flow space needs an open STEP file: the open model holds triangles, no CAD faces",
        )
    })
}

/// The STEP file a flow space file is taken out of, when `path` is one that
/// can be read.
pub fn step_beside(path: &Path) -> Option<PathBuf> {
    if !is_flow_space(path) {
        return None;
    }
    let file = FlowFile::read(&std::fs::read_to_string(path).ok()?).ok()?;
    Some(path.with_file_name(file.source.file))
}

/// Give `file` what it leaves to the STEP file `brep`: the names of the
/// parts `part` joins, and a kind and a material for each.
pub fn complete(file: &mut FlowFile, brep: &StepBrep, part: &Part) -> Result<(), String> {
    file.source.parts = part.names().to_vec();
    let names: Vec<&str> = part.names().iter().map(String::as_str).collect();
    let said = std::mem::take(&mut file.solids);
    file.solids = (solid_parts(brep, &names)?.into_iter())
        .map(|s| said.iter().find(|o| o.name == s.name).cloned().unwrap_or(s))
        .collect();
    Ok(())
}

/// Read the flow space file at `path` and the STEP file beside it as the
/// flow space it makes.
pub fn read_flow_space(path: &Path, hash: bool) -> Result<Mesh, MeshError> {
    let unreadable = |p: &Path, e: &dyn std::fmt::Display| {
        MeshError::new("MESH001", format!("{} cannot be read: {e}", p.display()))
    };
    let refused = |e: String| MeshError::new("MESH035", e);
    let bytes = std::fs::read(path).map_err(|e| unreadable(path, &e))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| refused("the flow space file is not UTF-8 text".into()))?;
    let mut file = FlowFile::read(text).map_err(refused)?;
    let beside = path.with_file_name(&file.source.file);
    let step = std::fs::read(&beside).map_err(|e| {
        refused(format!(
            "the STEP file {} this flow space is taken out of cannot be read: {e}; it lies in the same folder",
            beside.display()
        ))
    })?;
    file.source.check(&step).map_err(refused)?;
    let mut mesh = crate::step::read_step_bytes(&step, file.resolution)?;
    mesh.metadata
        .insert("step_name".into(), file.source.file.clone());
    let part = {
        let model = step_of(&mesh)?;
        let part = file.part(&model.brep).map_err(refused)?;
        complete(&mut file, &model.brep, &part).map_err(refused)?;
        part
    };
    match file.domain_of(&part) {
        Ok(domain) => mesh = take(&mesh, domain, part.names(), file.resolution)?,
        Err(e) => mesh.warnings.push(MeshError::new(
            "MESH036",
            format!("the part is shown, not its flow space: {e}"),
        )),
    }
    mesh.files = vec![path.to_path_buf(), beside];
    if hash {
        mesh.file_blake3 = vec![
            FileHash::Blake3.of_bytes(&bytes),
            FileHash::Blake3.of_bytes(&step),
        ];
    }
    if let Some(model) = mesh.step.as_mut().and_then(Arc::get_mut) {
        model.flow_file = Some(Arc::new(file));
        model.flow_part = Some(Arc::new(PartBox(part)));
    }
    Ok(mesh)
}
