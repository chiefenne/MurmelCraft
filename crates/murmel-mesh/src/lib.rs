//! The mesh model of MurmelCraft and its readers.
//!
//! A [`Mesh`] holds what the viewer needs from a KoflCraft hand-off
//! (KoflCraft `docs/foehncraft.md`): the points, the volume cells as
//! polyhedra (every cell a list of faces, every face a list of point ids),
//! the boundary faces with their patch, and the names and roles of zones
//! and patches. It is read-only: the viewer never edits a mesh.
//!
//! Readers never panic on a broken file. Every failure is a [`MeshError`]
//! with a registered diagnostic code (`MESH001` …), and counts a file
//! declares are checked against the file size before anything is
//! allocated from them (KoflCraft SW-17).

pub mod blocks;
mod boundary;
pub mod devices;
pub mod estimate;
pub mod evidence;
pub mod fasthash;
pub mod field;
pub mod flow_space;
pub mod fluent;
pub mod h5write;
pub mod hash;
pub mod hdf5;
pub mod hilbert;
pub mod liquid;
mod numbers;
pub mod par;
pub mod parcels;
pub mod particles;
pub mod polymesh;
pub mod profile;
pub mod step;
pub mod step_curves;
pub mod stl;
pub mod surface_file;
pub mod synth;
pub mod units;
pub mod vtkhdf;
mod vtu;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;

pub use boundary::NO_CELL;
pub use devices::{Devices, read_devices};
pub use evidence::{Evidence, EvidencePatch};
pub use field::{Component, Field, Location, Results};
pub use fluent::{read_fluent, read_fluent_bytes};
pub use hash::FileHash;
pub use parcels::{Parcels, read_parcels};
pub use polymesh::{PolyMeshFiles, read_polymesh, read_polymesh_bytes};
pub use vtkhdf::read_vtkhdf;
pub use vtu::{read_vtu, read_vtu_str};

/// A failure to read a mesh, with its diagnostic code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshError {
    /// Registered code, such as `MESH004`.
    pub code: &'static str,
    pub message: String,
}

impl MeshError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MeshError {}

/// The diagnostic codes this crate reports, with their meaning and fix.
/// The tool registry lists them in `diag.codes`.
pub const CODES: &[(&str, &str, &str)] = &[
    (
        "MESH001",
        "The mesh file cannot be read (missing, unreadable or not a file).",
        "Check the path and the file permissions.",
    ),
    (
        "MESH002",
        "The file is not a VTK XML UnstructuredGrid.",
        "Open a KoflCraft mesh or a FoehnCraft result (.vtu, .vtkhdf); other tools' meshes come in through File, Import (OpenFOAM polyMesh, VTK file).",
    ),
    (
        "MESH003",
        "The XML of the file is malformed or an expected element is missing.",
        "Write the file again; it may be truncated.",
    ),
    (
        "MESH004",
        "A count the file declares cannot fit in the file size.",
        "The file is truncated or its header is wrong; write it again.",
    ),
    (
        "MESH005",
        "A data array has the wrong number of values or a value that is not a number.",
        "Write the file again; it may be truncated or edited by hand.",
    ),
    (
        "MESH006",
        "A point, face or cell index is out of range.",
        "The connectivity is broken; write the file again.",
    ),
    (
        "MESH007",
        "The data encoding is not supported (appended or compressed data).",
        "Write the file with ascii or uncompressed binary (base64) arrays.",
    ),
    (
        "MESH008",
        "The file has a cell type the viewer does not read.",
        "Supported: polyhedron (42), tetra (10), hexahedron (12), wedge (13), pyramid (14), triangle (5), polygon (7), quad (9).",
    ),
    (
        "MESH009",
        "The polyhedron face stream (faces, faceoffsets) is broken.",
        "Write the file again; KoflCraft writes the legacy VTK polyhedron layout.",
    ),
    (
        "MESH010",
        "The mesh has no volume cells and no boundary faces.",
        "Open a volume mesh.",
    ),
    (
        "MESH012",
        "The file has more than one Piece.",
        "Write the mesh as one Piece.",
    ),
    (
        "MESH011",
        "mesh-evidence.json beside the mesh cannot be read; the mesh opens without it.",
        "Write the evidence again with KoflCraft or remove it.",
    ),
    (
        "MESH013",
        "The folder holds no OpenFOAM mesh, or the polyMesh lacks one of points, faces, owner, neighbour and boundary.",
        "Open a case folder, its constant folder or the polyMesh folder itself.",
    ),
    (
        "MESH014",
        "An OpenFOAM file is malformed: no FoamFile header, or a list or dictionary is broken.",
        "Write the mesh again; the file may be truncated or edited by hand.",
    ),
    (
        "MESH016",
        "The HDF5 structure of the file is broken: a signature, address or size does not fit the file.",
        "Write the file again; it may be truncated.",
    ),
    (
        "MESH017",
        "The file uses an HDF5 feature the reader does not support (a filter such as szip or h5py's LZF, a virtual dataset or an external file); the message names it.",
        "Write the file with contiguous or chunked datasets and the deflate or shuffle filters, as FoehnCraft, VTK and h5py's compression=\"gzip\" do.",
    ),
    (
        "MESH018",
        "The file is not a VTKHDF file, or its VTKHDF layout is broken (a block, dataset or count is missing or wrong, or the /VTKHDF Type attribute is missing or not text: the message names how it is stored).",
        "Open a .vtkhdf file written by FoehnCraft or VTK (VTKHDF 2.x, UnstructuredGrid or PartitionedDataSetCollection).",
    ),
    (
        "MESH019",
        "Opening the mesh was cancelled.",
        "Open it again when you want it.",
    ),
    (
        "MESH020",
        "The device file (FoehnCraft's spray/devices.vtu) cannot be read: not an ASCII VTK XML UnstructuredGrid of one Piece, a count or index out of range, a cell type other than faces and lines, or a part that does not fit its cell.",
        "Open the spray/devices.vtu a FoehnCraft run or its spray.place tool wrote; write it again if it was cut short or edited by hand.",
    ),
    (
        "BLOCK001",
        "The blocked VTKHDF file cannot be written: the folder is missing or read-only, the disk is full, or the output is the mesh being converted.",
        "Write to another path with room for about the size of the mesh file; the output must not be the input.",
    ),
    (
        "BLOCK002",
        "The block size is outside 16,384 to 1,048,576 cells.",
        "Leave it out for the default of 65,536 cells per block.",
    ),
    (
        "BLOCK003",
        "The mesh has no volume cells to put in blocks.",
        "Convert a volume mesh: a .vtu, an OpenFOAM polyMesh or a VTKHDF file.",
    ),
    (
        "BLOCK004",
        "The VTKHDF file has no block index, so it cannot open as an overview of a mesh beyond the memory budget.",
        "Convert it once with `murmel blocks make` (or the blocks.make tool), or raise the memory budget to read it whole.",
    ),
    (
        "BLOCK005",
        "The blocked VTKHDF file has no such block, or no block was asked for.",
        "Ask for blocks 0 to one less than the file's block count (the overview's `blocks`).",
    ),
    (
        "BLOCK006",
        "The regions drawn on a mesh open as an overview touch blocks whose cells need more memory than the budget, or a probe's block or the blocks its streamlines reach do (streamlines: more than a quarter of it).",
        "Make the regions smaller or fewer (each reads the blocks its box, sphere or slab touches), use fewer or shorter streamlines, or raise the memory budget (settings.set_memory).",
    ),
    (
        "MESH021",
        "The STL file cannot be read: an ASCII line breaks the solid, facet, outer loop, vertex, endloop, endfacet, endsolid structure or holds a coordinate that is not a finite number, or a binary file's size does not match its facet count (84 + 50 bytes per facet).",
        "Export the STL again from the CAD tool (ASCII or binary); the file may be truncated.",
    ),
    (
        "MESH022",
        "The STL surface is not closed: some edges belong to one facet only (open edges, holes or gaps between solids).",
        "It shows as it is; close the holes in the CAD tool before meshing, since KoflCraft refuses an open surface.",
    ),
    (
        "MESH023",
        "The STL surface is not manifold: some edges belong to more than two facets.",
        "It shows as it is; remove the doubled or touching facets in the CAD tool before meshing.",
    ),
    (
        "MESH024",
        "The facets of the STL surface are wound both ways: some edges are used twice in the same direction, so neighbouring facets face opposite sides.",
        "It shows as it is; let the CAD tool orient the normals consistently (outward) before meshing.",
    ),
    (
        "MESH025",
        "The closed STL surface encloses no positive volume: its facets are wound inward, or it is flat.",
        "It shows as it is; flip the normals outward in the CAD tool before meshing.",
    ),
    (
        "MESH026",
        "The STL surface is in several pieces that share no edge.",
        "It shows as it is; KoflCraft takes several closed pieces as one domain boundary, so check that each piece is meant.",
    ),
    (
        "MESH027",
        "The STL file has degenerate facets: two corners are the same point, or the three corners lie on one line.",
        "It shows as it is (each facet keeps its place in the file); remove them in the CAD tool before meshing.",
    ),
    (
        "MESH028",
        "The surface file cannot be written: the folder is missing or read-only, the disk is full, or the model has volume cells (a surface file holds a surface only).",
        "Write to another path; save a surface opened from an STL or a surface file.",
    ),
    (
        "MESH029",
        "The Fluent .msh file cannot be read: a section is broken or not closed, a number is not hexadecimal where it must be, a face refers to a node or cell that does not exist, a cell has no faces, the mesh is 2D, or the file is a Gmsh .msh.",
        "Write the mesh again from the mesher as a 3D Fluent mesh (ASCII or binary); the file may be truncated. A 2D mesh must be extruded in the mesher first.",
    ),
    (
        "MESH030",
        "The Fluent mesh opened, but a zone that is not interior has faces between two cells (a baffle or interface; they are read as interior faces), or it has periodic zones (read as ordinary patches).",
        "It shows as it is; check the named zones in the mesher if they are meant to be boundaries.",
    ),
    (
        "MESH031",
        "Parts of the STEP file are missing from the model: they could not be read, or a CAD face could not be cut into triangles.",
        "The rest shows; step.status lists the parts (skipped, refused). Export them again from the CAD program, or repair them there.",
    ),
    (
        "MESH032",
        "Some CAD faces of the STEP file stay farther from their triangles than the resolution asked for.",
        "It shows as it is; step.status lists the faces (coarser), and a finer resolution (step.set_resolution) brings the triangles closer.",
    ),
    (
        "MESH033",
        "The STEP file cannot be read: it is no STEP file, it is broken or cut off, or it holds no face that can be shown.",
        "Export the file again from the CAD program (AP203, AP214 or AP242, solids or surfaces).",
    ),
    (
        "MESH034",
        "The resolution cannot be used (a value out of range), or the open model has no CAD faces that could be cut again (an STL, a surface file).",
        "Give an angle of 1 to 15 degrees and lengths no smaller than the message says, on an open STEP file.",
    ),
    (
        "MESH035",
        "The flow space file (.flow.toml) cannot be opened: it is not one or holds a wrong value, the STEP file it names is not beside it, or that file has changed since.",
        "The message names the line or the file. When the STEP file changed, open it and mark the openings again: its faces and edges may have other numbers.",
    ),
    (
        "MESH036",
        "The openings in the flow space file make no closed space, so the part shows instead of its flow space.",
        "flow.status says why (problem): mark or close the holes it lists, then flow.use.",
    ),
    (
        "MESH015",
        "The OpenFOAM boundary patches do not cover the boundary faces once each (startFace, nFaces).",
        "Check constant/polyMesh/boundary; renumbering or checkMesh shows the faces of each patch.",
    ),
];

/// The codes of [`CODES`] that are warnings: the file opened and shows,
/// but something about it is wrong (the rest are errors: it did not
/// open).
pub const WARNINGS: &[&str] = &[
    "MESH011", "MESH022", "MESH023", "MESH024", "MESH025", "MESH026", "MESH027", "MESH030",
    "MESH031", "MESH032", "MESH036",
];

/// The type of a volume cell, classed by its faces (UI spec, Cell type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CellKind {
    Polyhedron,
    Prism,
    Hexahedron,
    Tetrahedron,
    Pyramid,
}

impl CellKind {
    pub const ALL: [CellKind; 5] = [
        CellKind::Polyhedron,
        CellKind::Prism,
        CellKind::Hexahedron,
        CellKind::Tetrahedron,
        CellKind::Pyramid,
    ];

    pub fn name(self) -> &'static str {
        match self {
            CellKind::Polyhedron => "polyhedron",
            CellKind::Prism => "prism",
            CellKind::Hexahedron => "hexahedron",
            CellKind::Tetrahedron => "tetrahedron",
            CellKind::Pyramid => "pyramid",
        }
    }

    /// 4 triangles: tet; 4 triangles and 1 quad: pyramid; 2 triangles and
    /// 3 quads: prism; 6 quads: hex; anything else: polyhedron.
    pub fn classify(face_sizes: impl IntoIterator<Item = usize>) -> CellKind {
        let (mut faces, mut tris, mut quads) = (0, 0, 0);
        for n in face_sizes {
            faces += 1;
            match n {
                3 => tris += 1,
                4 => quads += 1,
                _ => {}
            }
        }
        CellKind::of_counts(faces, tris, quads)
    }

    /// [`CellKind::classify`] from the number of faces, triangles and
    /// quads.
    pub fn of_counts(faces: usize, tris: usize, quads: usize) -> CellKind {
        match (faces, tris, quads) {
            (4, 4, 0) => CellKind::Tetrahedron,
            (5, 4, 1) => CellKind::Pyramid,
            (5, 2, 3) => CellKind::Prism,
            (6, 0, 6) => CellKind::Hexahedron,
            _ => CellKind::Polyhedron,
        }
    }
}

/// The role of a boundary patch as KoflCraft writes it (`boundary_roles`).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum PatchRole {
    Wall,
    Inlet,
    Outlet,
    Symmetry,
    Interface,
    Unspecified,
}

impl PatchRole {
    pub const ALL: [PatchRole; 6] = [
        PatchRole::Wall,
        PatchRole::Inlet,
        PatchRole::Outlet,
        PatchRole::Symmetry,
        PatchRole::Interface,
        PatchRole::Unspecified,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PatchRole::Wall => "wall",
            PatchRole::Inlet => "inlet",
            PatchRole::Outlet => "outlet",
            PatchRole::Symmetry => "symmetry",
            PatchRole::Interface => "interface",
            PatchRole::Unspecified => "unspecified",
        }
    }

    /// The role a patch name suggests, as KoflCraft guesses it
    /// (`PatchRole::from_name`): the first of inlet, outlet, wall,
    /// symmetry and interface the name holds, in any case.
    pub fn guess(name: &str) -> PatchRole {
        let n = name.to_ascii_lowercase();
        [
            ("inlet", PatchRole::Inlet),
            ("outlet", PatchRole::Outlet),
            ("wall", PatchRole::Wall),
            ("symmetry", PatchRole::Symmetry),
            ("interface", PatchRole::Interface),
        ]
        .into_iter()
        .find(|(k, _)| n.contains(k))
        .map_or(PatchRole::Unspecified, |(_, r)| r)
    }

    pub fn parse(s: &str) -> PatchRole {
        match s.trim() {
            "wall" => PatchRole::Wall,
            "inlet" => PatchRole::Inlet,
            "outlet" => PatchRole::Outlet,
            "symmetry" => PatchRole::Symmetry,
            "interface" => PatchRole::Interface,
            _ => PatchRole::Unspecified,
        }
    }
}

/// A boundary patch.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Patch {
    pub name: String,
    pub role: PatchRole,
    /// The name the source gave the patch when it differs from `name`:
    /// an STL solid name that is not a hand-off name (KoflCraft's patch
    /// map `source_name`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_name: Option<String>,
}

impl Patch {
    /// A patch with no source name.
    pub fn new(name: impl Into<String>, role: PatchRole) -> Self {
        Self {
            name: name.into(),
            role,
            source_name: None,
        }
    }
}

/// Polygons stored flat: `nodes[start[i]..start[i + 1]]` is polygon `i`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polygons {
    pub start: Vec<u32>,
    pub nodes: Vec<u32>,
}

impl Polygons {
    pub fn new() -> Self {
        Self {
            start: vec![0],
            nodes: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.start.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, i: usize) -> &[u32] {
        &self.nodes[self.start[i] as usize..self.start[i + 1] as usize]
    }

    pub fn push(&mut self, nodes: impl IntoIterator<Item = u32>) {
        self.nodes.extend(nodes);
        self.start.push(self.nodes.len() as u32);
    }

    pub fn iter(&self) -> impl Iterator<Item = &[u32]> {
        (0..self.len()).map(|i| self.get(i))
    }
}

/// Faces as the face topology reads them, each a slice of point ids:
/// [`Polygons`], or the faces a `.vtu` reader leaves in the stream it read
/// them from.
pub(crate) trait FaceList: Sync {
    fn count(&self) -> usize;
    fn face(&self, i: usize) -> &[u32];
}

impl FaceList for Polygons {
    fn count(&self) -> usize {
        self.len()
    }

    fn face(&self, i: usize) -> &[u32] {
        self.get(i)
    }
}

/// A face of a cell: its distinct face (`face:<id>`) with the points as
/// stored, and whether the cell lists them the other way round. Code that
/// needs the cell's own turn (volumes, winding numbers, sections) reads
/// [`CellFace::oriented`] or [`CellFace::at`]; code that needs only the
/// points reads `nodes`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellFace<'a> {
    pub id: u32,
    pub nodes: &'a [u32],
    pub flip: bool,
}

impl<'a> CellFace<'a> {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Point `i` in the cell's own order: the stored order, or for a
    /// flipped face its first point and then the others backwards.
    pub fn at(&self, i: usize) -> u32 {
        if self.flip && i > 0 {
            self.nodes[self.nodes.len() - i]
        } else {
            self.nodes[i]
        }
    }

    /// The points in the cell's own order (outward from the cell in a
    /// well-formed mesh).
    pub fn oriented(self) -> impl ExactSizeIterator<Item = u32> + Clone + 'a {
        (0..self.nodes.len()).map(move |i| self.at(i))
    }
}

/// A read-only volume mesh.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<[f64; 3]>,
    /// The distinct faces of the volume cells (`face:<u>`), each stored
    /// once, as its owner lists it (outward from the owner in a
    /// well-formed mesh); empty when there are no cells. A cell reads its
    /// faces through [`Mesh::cell`].
    pub distinct: Polygons,
    /// Cell `c` has the cell faces `cell_faces[c]..cell_faces[c + 1]`
    /// (indices into `cell_face_id` and `cell_face_flip`).
    pub cell_faces: Vec<u32>,
    pub cell_zone: Vec<u32>,
    pub cell_kind: Vec<CellKind>,
    /// Boundary faces and the patch of each.
    pub boundary: Polygons,
    pub boundary_patch: Vec<u32>,
    /// The volume cell each boundary face belongs to ([`NO_CELL`] when
    /// none matches).
    pub boundary_owner: Vec<u32>,
    /// Distinct faces of the volume cells (interior plus boundary); the
    /// length of `face_owner`.
    pub unique_faces: usize,
    /// The distinct face (`face:<n>`) each cell face is, by cell-face index.
    pub cell_face_id: Vec<u32>,
    /// Whether a cell face lists the points of its distinct face the
    /// other way round (the neighbour's side of the face), by cell-face
    /// index.
    pub cell_face_flip: Vec<bool>,
    /// Owner and neighbour cell of each distinct face ([`NO_CELL`] for no
    /// neighbour: a boundary face). The owner is the first cell that uses it.
    pub face_owner: Vec<u32>,
    pub face_neighbour: Vec<u32>,
    /// The distinct face of each boundary polygon, and the boundary polygon
    /// of each distinct face ([`NO_CELL`] when there is none).
    pub boundary_face_id: Vec<u32>,
    pub face_boundary: Vec<u32>,
    pub zones: Vec<String>,
    pub patches: Vec<Patch>,
    /// Further field-data strings (`koflcraft_version`, digests).
    pub metadata: BTreeMap<String, String>,
    /// True when the boundary was found from the cells (the file had no
    /// boundary polygons).
    pub boundary_extracted: bool,
    /// The files the mesh was read from: the `.vtu`, or the files of an
    /// OpenFOAM `polyMesh` (empty when read from memory).
    pub files: Vec<PathBuf>,
    /// The BLAKE3 hash (hex) of each of `files`, taken by the reader from
    /// the bytes it read (on other threads while it parses), so the file
    /// is not read twice; empty when the reader did not take them.
    pub file_blake3: Vec<String>,
    /// What the reader found wrong but showed anyway, each with its
    /// warning code ([`WARNINGS`]): an STL surface that is not closed,
    /// not manifold, wound both ways, of no positive volume, in several
    /// pieces or with degenerate facets; CAD faces of a STEP file that are
    /// missing from the picture or coarser than asked.
    pub warnings: Vec<MeshError>,
    /// The feature lines of a surface file 1.1 ([`surface_file`]): the
    /// lines with their marks, the settings they were found with and the
    /// small features; `None` for every other file.
    pub features: Option<surface_file::FeatureLines>,
    /// The CAD model behind the surface of a STEP file ([`step`]), the
    /// CAD face of every facet and the resolution they were cut at;
    /// `None` for every other file.
    pub step: Option<std::sync::Arc<step::StepModel>>,
    /// The counts [`Mesh::summary`] returns, taken the first time they
    /// are asked for: the model tree and the legend ask on every frame,
    /// and counting millions of cells each time held frames back. A mesh
    /// is not changed once read, so they stay true.
    summary: OnceLock<Summary>,
}

/// `bytes` as lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(2 * bytes.len());
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Counts and extent of a mesh, as `mesh.open` reports them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub points: usize,
    pub cells: usize,
    pub boundary_faces: usize,
    pub cell_kinds: BTreeMap<&'static str, usize>,
    pub zones: Vec<NamedCount>,
    pub patches: Vec<PatchCount>,
    pub bounds: Bounds,
    pub boundary_extracted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NamedCount {
    pub name: String,
    pub cells: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PatchCount {
    pub name: String,
    pub role: PatchRole,
    pub faces: usize,
}

/// An axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds {
    pub fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    /// The bounds of these points.
    pub fn of<'a>(points: impl IntoIterator<Item = &'a [f64; 3]>) -> Self {
        let mut b = Self::empty();
        for p in points {
            b.add(*p);
        }
        b
    }

    pub fn is_empty(&self) -> bool {
        (0..3).any(|k| self.min[k] > self.max[k])
    }

    pub fn add(&mut self, p: [f64; 3]) {
        for (k, v) in p.into_iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }

    pub fn center(&self) -> [f64; 3] {
        if self.is_empty() {
            return [0.0; 3];
        }
        [0, 1, 2].map(|k| 0.5 * (self.min[k] + self.max[k]))
    }

    /// Half the diagonal: the radius of the bounding sphere.
    pub fn radius(&self) -> f64 {
        if self.is_empty() {
            return 0.0;
        }
        let d: f64 = (0..3).map(|k| (self.max[k] - self.min[k]).powi(2)).sum();
        0.5 * d.sqrt()
    }
}

impl Mesh {
    pub fn cell_count(&self) -> usize {
        self.cell_faces.len().saturating_sub(1)
    }

    /// The faces of cell `c`, in the order the cell lists them.
    pub fn cell(&self, c: usize) -> impl Iterator<Item = CellFace<'_>> {
        self.cell_face_range(c).map(|f| {
            let id = self.cell_face_id[f];
            CellFace {
                id,
                nodes: self.distinct.get(id as usize),
                flip: self.cell_face_flip[f],
            }
        })
    }

    /// The faces of every cell as the cell lists them, cell by cell (each
    /// interior face twice): the layout of a VTK polyhedron's `faces`.
    pub fn cell_polygons(&self) -> Polygons {
        let mut p = Polygons::new();
        for c in 0..self.cell_count() {
            for f in self.cell(c) {
                p.push(f.oriented());
            }
        }
        p
    }

    /// The point ids of all faces of cell `c`, each as often as its faces
    /// use it.
    pub fn cell_points(&self, c: usize) -> impl Iterator<Item = u32> + '_ {
        self.cell(c).flat_map(|f| f.nodes.iter().copied())
    }

    /// The cell-face indices of cell `c`.
    pub fn cell_face_range(&self, c: usize) -> std::ops::Range<usize> {
        self.cell_faces[c] as usize..self.cell_faces[c + 1] as usize
    }

    /// The point ids of distinct face `u` (`face:<u>`), as its owner sees
    /// it (outward from the owner), or the boundary polygon when the mesh
    /// has no cells.
    pub fn face_nodes(&self, u: usize) -> &[u32] {
        if u < self.distinct.len() {
            return self.distinct.get(u);
        }
        match self.face_boundary.get(u) {
            Some(&b) if b != NO_CELL => self.boundary.get(b as usize),
            _ => &[],
        }
    }

    /// The cell across distinct face `u` from cell `c` ([`NO_CELL`] on
    /// the boundary).
    pub fn across(&self, u: usize, c: u32) -> u32 {
        let (o, n) = (self.face_owner[u], self.face_neighbour[u]);
        if o == c { n } else { o }
    }

    /// Take the patch roles KoflCraft recorded in its evidence (a patch map
    /// may have set them, BC-04); patches the evidence does not name keep
    /// the role the file gave.
    pub fn apply_evidence_roles(&mut self, evidence: &Evidence) {
        for p in &mut self.patches {
            if let Some(role) = evidence.patch(&p.name).and_then(|e| e.role.as_deref()) {
                p.role = PatchRole::parse(role);
            }
        }
        // The counts list each patch's role.
        self.summary.take();
    }

    /// Give the boundary faces new patches: `boundary_patch[b]` is the
    /// index into `patches` of boundary face `b` (the patch editor of a
    /// surface model, `murmel_engine::patches`). The counts are taken
    /// again the next time they are asked for.
    pub fn set_patches(&mut self, patches: Vec<Patch>, boundary_patch: Vec<u32>) {
        self.patches = patches;
        self.boundary_patch = boundary_patch;
        self.summary.take();
    }

    /// The bytes of the model's arrays (points, faces, cells, topology),
    /// as `murmel bench` reports the mesh model and region estimates
    /// scale it.
    pub fn model_bytes(&self) -> usize {
        self.points.len() * 24
            + (self.distinct.start.len() + self.distinct.nodes.len()) * 4
            + (self.boundary.start.len() + self.boundary.nodes.len()) * 4
            + (self.cell_faces.len() + self.cell_zone.len()) * 4
            + self.cell_kind.len() * std::mem::size_of::<CellKind>()
            + (self.boundary_patch.len() + self.boundary_owner.len()) * 4
            + (self.cell_face_id.len() + self.face_owner.len() + self.face_neighbour.len()) * 4
            + self.cell_face_flip.len()
            + (self.boundary_face_id.len() + self.face_boundary.len()) * 4
    }

    /// The bounds of the points the boundary uses (all points when there
    /// is no boundary).
    pub fn bounds(&self) -> Bounds {
        self.summary().bounds
    }

    /// [`Mesh::bounds`], measured now.
    fn measure_bounds(&self) -> Bounds {
        let mut b = Bounds::empty();
        if self.boundary.is_empty() {
            for &p in &self.points {
                b.add(p);
            }
        } else {
            for &n in &self.boundary.nodes {
                b.add(self.points[n as usize]);
            }
        }
        b
    }

    /// Counts and extent, as `mesh.open` reports them; taken the first
    /// time and kept.
    pub fn summary(&self) -> &Summary {
        self.summary.get_or_init(|| self.count())
    }

    /// The counts of [`Mesh::summary`], taken now.
    fn count(&self) -> Summary {
        let mut by_kind = [0usize; CellKind::ALL.len()];
        for &k in &self.cell_kind {
            by_kind[k as usize] += 1;
        }
        let kinds: BTreeMap<&'static str, usize> = CellKind::ALL
            .into_iter()
            .filter(|&k| by_kind[k as usize] > 0)
            .map(|k| (k.name(), by_kind[k as usize]))
            .collect();
        let mut zone_cells = vec![0usize; self.zones.len()];
        for &z in &self.cell_zone {
            if let Some(n) = zone_cells.get_mut(z as usize) {
                *n += 1;
            }
        }
        let mut patch_faces = vec![0usize; self.patches.len()];
        for &p in &self.boundary_patch {
            if let Some(n) = patch_faces.get_mut(p as usize) {
                *n += 1;
            }
        }
        Summary {
            points: self.points.len(),
            cells: self.cell_count(),
            boundary_faces: self.boundary.len(),
            cell_kinds: kinds,
            zones: self
                .zones
                .iter()
                .zip(zone_cells)
                .map(|(name, cells)| NamedCount {
                    name: name.clone(),
                    cells,
                })
                .collect(),
            patches: self
                .patches
                .iter()
                .zip(patch_faces)
                .map(|(p, faces)| PatchCount {
                    name: p.name.clone(),
                    role: p.role,
                    faces,
                })
                .collect(),
            bounds: self.measure_bounds(),
            boundary_extracted: self.boundary_extracted,
        }
    }
}

/// Read a mesh: a `.vtu` file, an STL surface (`.stl`), a CAD model
/// (`.step`, `.stp`, at the normal resolution), a flow space file
/// (`.flow.toml`, [`flow_space`]), a Fluent mesh (`.msh`), or an OpenFOAM mesh given by its case,
/// `constant` or `polyMesh` folder, a `.foam` file in the case or one of
/// the polyMesh files ([`polymesh::is_openfoam`]).
pub fn read(path: &Path) -> Result<Mesh, MeshError> {
    read_results(path).map(|(m, _)| m)
}

/// Read a mesh and the fields that come with it: a `.vtkhdf` result
/// (FoehnCraft's `fields.vtkhdf`), the data arrays of a `.vtu`, or an
/// OpenFOAM mesh (no fields yet).
pub fn read_results(path: &Path) -> Result<(Mesh, field::Results), MeshError> {
    read_results_with(path, true)
}

/// As [`read_results`]. With `hash` false the readers do not take the
/// BLAKE3 hash of the files beside the parsing and leave
/// [`Mesh::file_blake3`] empty: the window opens a mesh first and hashes
/// its files afterwards ([`FileHash::of_file`]), since hashing a large
/// file can take longer than reading it.
pub fn read_results_with(path: &Path, hash: bool) -> Result<(Mesh, field::Results), MeshError> {
    read_results_at(path, hash, step::Resolution::default())
}

/// As [`read_results_with`], the faces of a STEP file cut into triangles
/// at `resolution` (every other file is as fine as it is, a flow space file
/// as fine as it says).
pub fn read_results_at(
    path: &Path,
    hash: bool,
    resolution: step::Resolution,
) -> Result<(Mesh, field::Results), MeshError> {
    if step::is_step(path) {
        return step::read_step_at(path, hash, resolution).map(|m| (m, field::Results::default()));
    }
    if flow_space::is_flow_space(path) {
        return flow_space::read_flow_space(path, hash).map(|m| (m, field::Results::default()));
    }
    if stl::is_stl(path) {
        return stl::read_stl_with(path, hash).map(|m| (m, field::Results::default()));
    }
    if path.is_file() && vtkhdf::is_vtkhdf(path) {
        return vtkhdf::read_vtkhdf_with(path, hash);
    }
    if fluent::is_fluent(path) {
        return fluent::read_fluent_with(path, hash).map(|m| (m, field::Results::default()));
    }
    let vtu = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("vtu"));
    if !vtu && polymesh::is_openfoam(path) {
        return polymesh::read_polymesh_with(path, hash).map(|m| (m, field::Results::default()));
    }
    let (mut mesh, results) = vtu::read_vtu_file(path, hash)?;
    mesh.files = vec![path.to_path_buf()];
    Ok((mesh, results))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the counts are taken once and agree with the cells,
    /// zones and patches. Breaks if the cache is dropped (the tree would
    /// count millions of cells every frame again) or a kind with no
    /// cells is listed.
    #[test]
    fn summary_is_counted_once() {
        let m = synth::honeycomb(4);
        let s = m.summary();
        assert!(std::ptr::eq(s, m.summary()));
        assert_eq!(s.cells, m.cell_count());
        assert_eq!(s.cell_kinds.values().sum::<usize>(), m.cell_count());
        assert!(s.cell_kinds.values().all(|&n| n > 0));
        assert_eq!(
            s.zones.iter().map(|z| z.cells).sum::<usize>(),
            m.cell_count()
        );
        assert_eq!(
            s.patches.iter().map(|p| p.faces).sum::<usize>(),
            m.boundary.len()
        );
        assert_eq!(*s, m.count());
        assert_eq!(m.bounds(), m.measure_bounds());
        let mut m = m;
        let roles = |m: &Mesh| {
            m.summary()
                .patches
                .iter()
                .map(|p| p.role)
                .collect::<Vec<_>>()
        };
        let before = roles(&m);
        let name = m.patches[0].name.clone();
        assert_ne!(before[0], PatchRole::Symmetry);
        let text = serde_json::json!({
            "format": evidence::FORMAT,
            "summary": {"patches": [{"name": name, "role": "symmetry"}]},
        })
        .to_string();
        let e = Evidence::parse(&text).unwrap();
        m.apply_evidence_roles(&e);
        assert_eq!(roles(&m)[0], PatchRole::Symmetry);
        assert_eq!(roles(&m)[1..], before[1..]);
    }

    /// Invariant: the spec's face-count rules class KoflCraft's prism
    /// layers (polyhedra with prism topology) as prisms. A change that
    /// classed by VTK type instead would show every layer as a polyhedron.
    #[test]
    fn classify_by_faces() {
        assert_eq!(CellKind::classify([3, 3, 3, 3]), CellKind::Tetrahedron);
        assert_eq!(CellKind::classify([4, 3, 3, 3, 3]), CellKind::Pyramid);
        assert_eq!(CellKind::classify([3, 4, 4, 4, 3]), CellKind::Prism);
        assert_eq!(CellKind::classify([4; 6]), CellKind::Hexahedron);
        assert_eq!(
            CellKind::classify([5, 5, 4, 4, 4, 4, 4]),
            CellKind::Polyhedron
        );
        assert_eq!(CellKind::classify([4, 4, 4, 4, 4]), CellKind::Polyhedron);
    }
}
