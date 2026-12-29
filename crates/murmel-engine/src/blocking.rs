//! The open blocking of the Blocking editor (plan "Manual mesh blocking
//! editor", Final design, stage M1 "See"): a block topology of
//! KoflCraft's block mesher (`koflcraft.block-topology`) held as
//! KoflCraft's own [`TopologyFile`] from the crate both programs share
//! (`mesh-blocking`, BE-02, SW-21), the live check of it, the selection of
//! corners, edges, faces and blocks, the look of its depth cues, and what
//! the renderer draws of it.
//!
//! MurmelCraft holds no second block model and writes no block maths:
//! the check is the crate's, the curves of the edges are the crate's
//! evaluators. Until the crate reads walls itself (KoflCraft stage K3)
//! the STL and surface files a topology names are read here, with
//! MurmelCraft's readers that follow KoflCraft's STL rules, and handed to
//! the crate as [`TopologyFile::meshes`].
//!
//! Stage M2 "Corners" adds the edits ([`edits`]): corners placed,
//! moved, welded, removed and tied through the crate's edits, the
//! editor's tools and its own history.
//!
//! Item ids (`block.select`, the Blocking panel): `corner:<n>` (the
//! file's vertex `n`, counted from 0 as KoflCraft counts them),
//! `edge:<a>-<b>`, `face:<a>-<b>-<c>-<d>` (corners in increasing order,
//! so a face shared by two blocks has one id) and `block:<n>`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::DVec3;
use mesh_blocking::algo::distribution::Evaluator;
use mesh_blocking::model::{self, BLOCK_FACES, Curve};
use mesh_blocking::{SurfaceShape, TopologyFile, Vec3, Walls};
use murmel_mesh::MeshError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::camera::Camera;

/// Samples along a curved edge (arc, spline) when it is drawn and picked.
pub const CURVE_SAMPLES: usize = 24;

/// How far from the pointer a corner or an edge can be picked, pixels.
pub const PICK_PX: f64 = 8.0;

/// Limits of the look's values.
pub const MIN_LINE_PX: f32 = 1.0;
pub const MAX_LINE_PX: f32 = 6.0;
pub const MIN_CORNER_PX: f32 = 3.0;
pub const MAX_CORNER_PX: f32 = 16.0;

fn err(code: &'static str, message: impl Into<String>) -> MeshError {
    MeshError::new(code, message.into())
}

/// How block edges behind the wall are drawn (BE-52).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hidden {
    /// Dimmed towards the background and dashed (the card's default).
    #[default]
    Dimmed,
    /// As the edges in front.
    Shown,
    /// Not drawn.
    Off,
}

impl Hidden {
    pub const ALL: [Hidden; 3] = [Hidden::Dimmed, Hidden::Shown, Hidden::Off];

    pub fn key(self) -> &'static str {
        match self {
            Hidden::Dimmed => "dimmed",
            Hidden::Shown => "shown",
            Hidden::Off => "off",
        }
    }
}

/// The look of the blocking: the depth cues of card 14 ("All, plus rock
/// view": hidden parts dimmed, depth fade, halos and the rock view, all
/// on), the see-through wall of card 13 (35 %) and the widths. Every
/// value can be saved as your default (`[defaults.blocking]`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub hidden: Hidden,
    /// How much of the background a hidden edge takes on, 0 to 1.
    pub dim: f32,
    /// How much of the background the farthest edges take on (depth
    /// fade), 0 (off) to 1.
    pub fade: f32,
    /// A gap in the background's colour around each edge, so an edge in
    /// front breaks the ones behind it (Everts et al., "Depth-dependent
    /// halos", IEEE TVCG 15(6), 2009).
    pub halos: bool,
    /// The view rocks a few degrees to and fro while the pointer rests
    /// in it (BE-58: after 2.5 s), so depth shows by motion.
    pub rock: bool,
    /// The wall's opacity while the editor is open (card 13: 35 %).
    pub wall_opacity: f32,
    /// The width of block edges and of the corner marks, pixels.
    pub line_px: f32,
    pub corner_px: f32,
    /// How far inside the wall a new corner clicked on it lands (BE-38),
    /// in the model's units; 0: on the wall, tied to it.
    pub inset: f64,
    /// The cells along each edge of a new block that no neighbour gives
    /// a count (BE-45 in part: counts per chain).
    pub cells: usize,
}

/// The most cells along an edge of a new block.
pub const MAX_CELLS: usize = 10_000;

impl Default for Look {
    fn default() -> Self {
        Look {
            hidden: Hidden::Dimmed,
            dim: 0.55,
            fade: 0.45,
            halos: true,
            rock: true,
            wall_opacity: 0.35,
            line_px: 2.0,
            corner_px: 7.0,
            inset: 0.0,
            cells: 8,
        }
    }
}

/// The keys of [`Look`] that are defaults of kind `blocking`.
pub const LOOK_KEYS: [&str; 10] = [
    "hidden",
    "dim",
    "fade",
    "halos",
    "rock",
    "wall_opacity",
    "line_px",
    "corner_px",
    "inset",
    "cells",
];

impl Look {
    /// The look your defaults give.
    pub fn from_defaults(d: &crate::defaults::Defaults) -> Look {
        d.apply(crate::defaults::Kind::Blocking, Look::default())
    }

    /// Whether every value is within its limits.
    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, x: f32, lo: f32, hi: f32| {
            if x.is_finite() && (lo..=hi).contains(&x) {
                Ok(())
            } else {
                Err(format!("{name} = {x} is outside {lo} to {hi}"))
            }
        };
        within("dim", self.dim, 0.0, 1.0)?;
        within("fade", self.fade, 0.0, 1.0)?;
        within(
            "wall_opacity",
            self.wall_opacity,
            crate::geometry::MIN_OPACITY,
            1.0,
        )?;
        within("line_px", self.line_px, MIN_LINE_PX, MAX_LINE_PX)?;
        within("corner_px", self.corner_px, MIN_CORNER_PX, MAX_CORNER_PX)?;
        if !(self.inset.is_finite() && self.inset >= 0.0) {
            return Err(format!("inset = {} is not 0 or more", self.inset));
        }
        if !(1..=MAX_CELLS).contains(&self.cells) {
            return Err(format!(
                "cells = {} is outside 1 to {MAX_CELLS}",
                self.cells
            ));
        }
        Ok(())
    }
}

/// What a click may pick (BE-61: what is in front wins; the filter per
/// kind stays).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    /// Corners before edges before faces where they lie at one place.
    #[default]
    Any,
    Corners,
    Edges,
    Faces,
    Blocks,
}

impl Filter {
    pub const ALL: [Filter; 5] = [
        Filter::Any,
        Filter::Corners,
        Filter::Edges,
        Filter::Faces,
        Filter::Blocks,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Filter::Any => "any",
            Filter::Corners => "corners",
            Filter::Edges => "edges",
            Filter::Faces => "faces",
            Filter::Blocks => "blocks",
        }
    }
}

/// A picked item of the blocking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pick {
    Corner(usize),
    /// The two corners, the smaller first.
    Edge([usize; 2]),
    /// The four corners in increasing order.
    Face([usize; 4]),
    Block(usize),
}

impl Pick {
    pub fn id(&self) -> String {
        match self {
            Pick::Corner(v) => format!("corner:{v}"),
            Pick::Edge([a, b]) => format!("edge:{a}-{b}"),
            Pick::Face(f) => format!("face:{}-{}-{}-{}", f[0], f[1], f[2], f[3]),
            Pick::Block(b) => format!("block:{b}"),
        }
    }

    /// The item an id names, if it is one of the blocking's.
    pub fn parse(id: &str, b: &Blocking) -> Option<Pick> {
        let (kind, rest) = id.split_once(':')?;
        let nums: Option<Vec<usize>> = rest.split('-').map(|x| x.trim().parse().ok()).collect();
        let nums = nums?;
        let p = match (kind, nums.as_slice()) {
            ("corner", &[v]) => Pick::Corner(v),
            ("edge", &[a, c]) => Pick::Edge(edge_key(a, c)),
            ("face", &[a, c, d, e]) => Pick::Face(model::face_key([a, c, d, e])),
            ("block", &[n]) => Pick::Block(n),
            _ => return None,
        };
        b.has(p).then_some(p)
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Pick::Corner(_) => "corner",
            Pick::Edge(_) => "edge",
            Pick::Face(_) => "face",
            Pick::Block(_) => "block",
        }
    }
}

fn edge_key(a: usize, b: usize) -> [usize; 2] {
    if a <= b { [a, b] } else { [b, a] }
}

/// One finding of the live check.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    /// KoflCraft's kind: `vertex`, `block`, `edge`, `count_chain`,
    /// `face`, `patch`, `surface`, or `file` when the topology itself
    /// cannot be made.
    pub kind: String,
    pub message: String,
    /// The blocks the message names.
    pub blocks: Vec<usize>,
}

/// The live check (BE-40: it warns and never takes an edit back): the
/// counts when the crate's check passes, else every issue; and the tie
/// check's warnings, which never fail it (KoflCraft's `check_ties`: a
/// tied corner off its target, kind `tie`; a corner on the wall that
/// lies on a line, kind `tie_hint`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CheckList {
    pub passed: bool,
    pub blocks: usize,
    pub cells: usize,
    pub points: usize,
    pub chains: usize,
    pub issues: Vec<Issue>,
    pub ties: Vec<Issue>,
}

/// The blocks a check message names ("block 3", "blocks 2 and 5").
fn named_blocks(message: &str, count: usize) -> Vec<usize> {
    let mut out = BTreeSet::new();
    let words: Vec<&str> = message
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for (i, w) in words.iter().enumerate() {
        if *w == "block" || *w == "blocks" {
            for n in words[i + 1..].iter().take(4) {
                match n.parse::<usize>() {
                    Ok(k) if k < count => {
                        out.insert(k);
                    }
                    _ if *n == "and" => {}
                    _ => break,
                }
            }
        }
    }
    out.into_iter().collect()
}

/// The check of `file` by the shared crate.
pub fn check(file: &TopologyFile) -> CheckList {
    let n = file.blocks.len();
    let mut out = CheckList {
        blocks: n,
        ..CheckList::default()
    };
    let t = match file.topology() {
        Ok(t) => t,
        Err(e) => {
            out.issues.push(Issue {
                kind: "file".into(),
                blocks: named_blocks(&e.message, n),
                message: e.message,
            });
            return out;
        }
    };
    match mesh_blocking::algo::check(&t) {
        Ok(c) => {
            out.passed = true;
            out.cells = c.cells;
            out.points = c.points;
            out.chains = c.chains.len();
        }
        Err(issues) => {
            out.issues = issues
                .into_iter()
                .map(|i| Issue {
                    kind: i.kind.to_string(),
                    blocks: named_blocks(&i.message, n),
                    message: i.message,
                })
                .collect();
        }
    }
    out
}

/// A segment of a block edge as the renderer draws it, in world
/// coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawLine {
    pub a: [f64; 3],
    pub b: [f64; 3],
    /// Linear colour.
    pub color: [f32; 3],
    pub selected: bool,
    /// Its width as a share of [`Look::line_px`].
    pub width: f32,
}

/// A corner mark of [`Look::corner_px`] about the corner, in the shape
/// of its tie (BE-31, BE-52).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawMark {
    pub at: [f64; 3],
    pub color: [f32; 3],
    pub selected: bool,
    pub shape: MarkShape,
    /// No block uses the corner yet: drawn hollow.
    pub loose: bool,
    /// The pointer is over it: drawn larger.
    pub hover: bool,
}

/// The shape of a corner mark: what the corner is tied to (BE-31: "shown
/// by its shape").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkShape {
    /// Free: a square.
    #[default]
    Free,
    /// On the wall: a dot.
    Wall,
    /// On a line of the wall: a diamond.
    Line,
    /// On a fixed point: a triangle.
    Fixed,
}

impl MarkShape {
    pub fn of(tie: Option<&mesh_blocking::Tie>) -> MarkShape {
        match tie {
            None => MarkShape::Free,
            Some(mesh_blocking::Tie::Wall { .. }) => MarkShape::Wall,
            Some(mesh_blocking::Tie::Line { .. }) => MarkShape::Line,
            Some(mesh_blocking::Tie::Fixed { .. }) => MarkShape::Fixed,
        }
    }

    /// Its number in the renderer's flags.
    pub fn code(self) -> u32 {
        match self {
            MarkShape::Free => 0,
            MarkShape::Wall => 1,
            MarkShape::Line => 2,
            MarkShape::Fixed => 3,
        }
    }
}

/// What the renderer draws of the blocking (the Final design: "the
/// engine tells the renderer what to draw"): its edges as wide lines and
/// its corners as marks, tested against the wall's depth.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockDraw {
    pub lines: Vec<DrawLine>,
    pub marks: Vec<DrawMark>,
    /// The box about every corner and edge sample.
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub look: Look,
    /// Changes whenever anything drawn changes, so it is uploaded once.
    pub revision: u64,
}

impl BlockDraw {
    pub fn centre(&self) -> [f64; 3] {
        std::array::from_fn(|k| 0.5 * (self.lo[k] + self.hi[k]))
    }

    /// Half the box's diagonal.
    pub fn radius(&self) -> f64 {
        let d: f64 = (0..3).map(|k| (self.hi[k] - self.lo[k]).powi(2)).sum();
        0.5 * d.sqrt()
    }
}

/// The open blocking.
#[derive(Clone, Debug)]
pub struct Blocking {
    /// The file it was opened from or saved to last.
    pub path: PathBuf,
    /// KoflCraft's topology, with the wall's triangles read.
    pub file: TopologyFile,
    pub check: CheckList,
    pub selection: Vec<Pick>,
    pub filter: Filter,
    pub look: Look,
    /// What the wall readers said (a surface that cannot be read yet).
    pub notes: Vec<String>,
    /// Whether it changed since it was opened or saved.
    pub unsaved: bool,
    pub revision: u64,
    /// The edits that can be taken back and done again (BE-07).
    pub history: History,
    /// The tool of the editor's strip that the pointer works with.
    pub tool: Tool,
    /// What the pointer is over: the corner drawn larger, the target the
    /// snap marker names.
    pub hover: Option<Target>,
    /// KoflCraft's curved wall of each STL surface read (stage K3, BE-62),
    /// built when the blocking opens and again when its surfaces change.
    pub walls: Arc<Walls>,
    walls_key: String,
    /// The corners picked for the next block (the Corners tool, stage
    /// M3), in the order clicked: four make a face that a drag pulls, the
    /// eighth builds the block.
    pub ring: Vec<usize>,
    /// What the pointer would build or cut (the Section, Extrude and
    /// Split tools), drawn over the view.
    pub preview: Option<Preview>,
    /// The duct's line a sweep's pull was read along, kept for the
    /// gesture: the face's centre it starts at and the line.
    duct: Option<DuctLine>,
}

/// A face's centre and the duct's line through it, as (arc length,
/// point) pairs.
type DuctLine = ([f64; 3], Vec<(f64, Vec3)>);

mod build;
mod connect;
mod edits;
pub use build::{Grow, Preview};
pub use connect::{Action, Connected, Joint};
pub use edits::{History, MAX_UNDO, SnapMode, Target, Tool};
/// A corner of a block to be built: one of the file's, or a new one with
/// its tie (the shared crate's).
pub use mesh_blocking::build::Corner;
/// A face's four corners in increasing order: the key a picked face has.
pub use mesh_blocking::model::face_key;
/// What a corner is tied to (file format 1.3), as the crate has it; the
/// crate's point type, for asking its walls.
pub use mesh_blocking::{FixedPoint, Tie, Vec3 as WallVec};

/// A block's twelve edges as corner pairs of the file.
fn block_edges(b: &mesh_blocking::BlockFile) -> impl Iterator<Item = [usize; 2]> + '_ {
    model::block_edges().into_iter().map(move |(axis, c)| {
        let mut d = c;
        d[axis] = 1;
        [
            b.vertices[model::corner_slot(c[0], c[1], c[2])],
            b.vertices[model::corner_slot(d[0], d[1], d[2])],
        ]
    })
}

/// A block's six faces as corner quads in the order round the face.
fn block_faces(b: &mesh_blocking::BlockFile) -> [[usize; 4]; 6] {
    BLOCK_FACES.map(|f| {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| b.vertices[model::face_corner_slot(f, i, j)])
    })
}

fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn a3(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

impl Blocking {
    /// Read the topology at `path` and the walls it names.
    pub fn open(path: &Path, look: Look) -> Result<Blocking, MeshError> {
        let bytes = std::fs::read(path).map_err(|e| {
            err(
                "BLOCKING001",
                format!("{} cannot be read: {e}", path.display()),
            )
        })?;
        let file =
            parse(&bytes).map_err(|m| err("BLOCKING001", format!("{}: {m}", path.display())))?;
        Ok(Blocking::from_file(path, file, look))
    }

    /// A blocking of `file`, as if read from `path` (its walls are read
    /// relative to its folder).
    pub fn from_file(path: &Path, mut file: TopologyFile, look: Look) -> Blocking {
        let dir = path.parent().unwrap_or(Path::new("."));
        let notes = read_walls(&mut file, dir);
        let mut b = Blocking {
            path: path.to_path_buf(),
            file,
            check: CheckList::default(),
            selection: Vec::new(),
            filter: Filter::Any,
            look,
            notes,
            unsaved: false,
            revision: 1,
            history: History::default(),
            tool: Tool::default(),
            hover: None,
            walls: Arc::default(),
            walls_key: String::new(),
            ring: Vec::new(),
            preview: None,
            duct: None,
        };
        b.recheck();
        b
    }

    /// Build the walls again when the surfaces changed (their names,
    /// files and kept or relaxed lines; not their faces), then run the
    /// live check and the tie check.
    pub fn recheck(&mut self) {
        let key: String = self
            .file
            .surfaces
            .iter()
            .filter(|s| s.shape.is_mesh())
            .map(|s| {
                json!([s.name, s.shape, s.edges]).to_string()
                    + &self
                        .file
                        .meshes
                        .iter()
                        .find(|m| m.0 == s.name)
                        .map_or(0, |m| m.2.len())
                        .to_string()
            })
            .collect::<Vec<_>>()
            .join("|");
        if key != self.walls_key {
            self.walls = Arc::new(Walls::of(&self.file));
            self.walls_key = key;
        }
        self.check = check(&self.file);
        let (issues, hints) = mesh_blocking::check_ties(&self.file, &self.walls);
        let tie = |kind: &str, message: String| Issue {
            kind: kind.into(),
            message,
            blocks: Vec::new(),
        };
        self.check.ties = issues
            .into_iter()
            .map(|i| tie("tie", i.message))
            .chain(hints.into_iter().map(|h| tie("tie_hint", h.message)))
            .collect();
    }

    /// The wall files the topology names that exist, relative to its folder.
    pub fn wall_files(&self) -> Vec<PathBuf> {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        self.file
            .surfaces
            .iter()
            .filter_map(|s| match &s.shape {
                SurfaceShape::Stl { file, .. } => Some(dir.join(file)),
                _ => None,
            })
            .collect()
    }

    /// Write the topology to `path` (KoflCraft's JSON, as `kofl mesh`
    /// reads it, written by the shared crate: format 1.3 when a corner
    /// has a tie or an edge a way, else 1.0, so older builds read it);
    /// the walls it names keep their names relative to the folder it was
    /// read from.
    pub fn save(&mut self, path: &Path) -> Result<(), MeshError> {
        let text = self
            .file
            .to_text()
            .map_err(|e| err("BLOCKING005", e.message))?;
        std::fs::write(path, text).map_err(|e| {
            err(
                "BLOCKING005",
                format!("{} cannot be written: {e}", path.display()),
            )
        })?;
        self.path = path.to_path_buf();
        self.file.settle_version();
        self.mark_saved();
        Ok(())
    }

    /// Note a change of what is drawn.
    pub fn touch(&mut self) {
        self.revision += 1;
    }

    pub fn has(&self, p: Pick) -> bool {
        let f = &self.file;
        match p {
            Pick::Corner(v) => v < f.vertices.len(),
            Pick::Block(b) => b < f.blocks.len(),
            Pick::Edge(e) => self.edges().contains(&e),
            Pick::Face(q) => self.faces().iter().any(|(k, _, _)| *k == q),
        }
    }

    /// Every block edge once, as a sorted corner pair.
    pub fn edges(&self) -> BTreeSet<[usize; 2]> {
        self.file
            .blocks
            .iter()
            .flat_map(|b| block_edges(b).map(|[a, c]| edge_key(a, c)))
            .filter(|[a, c]| a != c)
            .collect()
    }

    /// Every block face once: its key, its corners round it and the
    /// blocks it bounds.
    pub fn faces(&self) -> Vec<([usize; 4], [usize; 4], Vec<usize>)> {
        let mut out: BTreeMap<[usize; 4], ([usize; 4], Vec<usize>)> = BTreeMap::new();
        for (k, b) in self.file.blocks.iter().enumerate() {
            for q in block_faces(b) {
                out.entry(model::face_key(q))
                    .or_insert_with(|| (q, Vec::new()))
                    .1
                    .push(k);
            }
        }
        out.into_iter().map(|(k, (q, b))| (k, q, b)).collect()
    }

    fn point(&self, v: usize) -> Option<[f64; 3]> {
        self.file.vertices.get(v).copied()
    }

    /// The points along edge `e` from its first corner to its second:
    /// the file's curve when it gives one, else the straight line.
    pub fn edge_points(&self, e: [usize; 2]) -> Vec<[f64; 3]> {
        let (Some(a), Some(b)) = (self.point(e[0]), self.point(e[1])) else {
            return Vec::new();
        };
        let spec = self
            .file
            .edges
            .iter()
            .find(|x| x.vertices == e || x.vertices == [e[1], e[0]]);
        let Some(spec) = spec else {
            return vec![a, b];
        };
        let reversed = spec.vertices[0] != e[0];
        let curve = match &spec.curve {
            mesh_blocking::CurveFile::Line => return vec![a, b],
            mesh_blocking::CurveFile::Arc { through } => Curve::Arc {
                through: v3(*through),
            },
            mesh_blocking::CurveFile::Spline { through } => Curve::Spline {
                through: through.iter().map(|p| v3(*p)).collect(),
            },
        };
        let (s, t) = if reversed { (b, a) } else { (a, b) };
        let Ok(ev) = Evaluator::new(v3(s), v3(t), &curve) else {
            // A curve the check refuses: drawn straight, the check lists it.
            return vec![a, b];
        };
        let mut pts: Vec<[f64; 3]> = (0..=CURVE_SAMPLES)
            .map(|k| match k {
                0 => s,
                k if k == CURVE_SAMPLES => t,
                k => a3(ev.at(k as f64 / CURVE_SAMPLES as f64)),
            })
            .collect();
        if reversed {
            pts.reverse();
        }
        pts
    }

    /// The selection as the blocks, edges and corners it lights.
    fn lit(&self) -> (BTreeSet<[usize; 2]>, BTreeSet<usize>) {
        let mut edges = BTreeSet::new();
        let mut corners = BTreeSet::new();
        for p in &self.selection {
            match *p {
                Pick::Corner(v) => {
                    corners.insert(v);
                }
                Pick::Edge(e) => {
                    edges.insert(e);
                }
                Pick::Face(_) => {
                    if let Some((_, q, _)) = self
                        .faces()
                        .into_iter()
                        .find(|(k, _, _)| Pick::Face(*k) == *p)
                    {
                        for i in 0..4 {
                            edges.insert(edge_key(q[i], q[(i + 1) % 4]));
                        }
                    }
                }
                Pick::Block(b) => {
                    if let Some(b) = self.file.blocks.get(b) {
                        edges.extend(block_edges(b).map(|[a, c]| edge_key(a, c)));
                    }
                }
            }
        }
        (edges, corners)
    }

    /// What the renderer draws, in the colours of `tokens`.
    pub fn draw(&self, tokens: &crate::theme::Tokens) -> BlockDraw {
        let f = &tokens.mesh.field;
        let edge = f.block_edge.linear();
        let corner = f.block_corner.linear();
        let sel = tokens.mesh.selection.linear();
        let (lit_edges, lit_corners) = self.lit();
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut grow = |p: [f64; 3]| {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        };
        let mut lines = Vec::new();
        for e in self.edges() {
            let pts = self.edge_points(e);
            let selected = lit_edges.contains(&e);
            for w in pts.windows(2) {
                grow(w[0]);
                grow(w[1]);
                lines.push(DrawLine {
                    a: w[0],
                    b: w[1],
                    color: if selected { sel } else { edge },
                    selected,
                    width: 1.0,
                });
            }
        }
        // Every corner, the loose ones (no block uses them yet) hollow,
        // each in the shape of its tie (BE-52).
        let used: BTreeSet<usize> = self.file.blocks.iter().flat_map(|b| b.vertices).collect();
        let hover = self.hover.as_ref().and_then(Target::corner);
        let marks = (0..self.file.vertices.len())
            .filter_map(|v| {
                let at = self.point(v)?;
                grow(at);
                let selected = lit_corners.contains(&v);
                Some(DrawMark {
                    at,
                    color: if selected { sel } else { corner },
                    selected,
                    shape: MarkShape::of(self.file.ties.get(&v)),
                    loose: !used.contains(&v),
                    hover: hover == Some(v),
                })
            })
            .collect();
        if lo[0] > hi[0] {
            lo = [0.0; 3];
            hi = [0.0; 3];
        }
        BlockDraw {
            lines,
            marks,
            lo,
            hi,
            look: self.look,
            revision: self.revision,
        }
    }

    /// The item under `ndc` (-1..1, y up) of a viewport `px` pixels wide
    /// and high seen through `camera`, for a scene about `origin` of
    /// `radius`: corners and edges within [`PICK_PX`] of the pointer,
    /// faces under it. What is in front wins; of items at one place,
    /// corners before edges before faces (BE-61). Blocks are picked
    /// through their faces: the front one's block.
    pub fn pick(
        &self,
        camera: &Camera,
        ndc: [f64; 2],
        px: [f64; 2],
        origin: [f64; 3],
        radius: f64,
    ) -> Option<Pick> {
        self.pick_with(self.filter, camera, ndc, px, origin, radius)
    }

    /// [`Blocking::pick`] through `filter` instead of the panel's (the
    /// Extrude tool picks faces, the Split tool edges).
    pub fn pick_with(
        &self,
        filter: Filter,
        camera: &Camera,
        ndc: [f64; 2],
        px: [f64; 2],
        origin: [f64; 3],
        radius: f64,
    ) -> Option<Pick> {
        let aspect = px[0].max(1.0) / px[1].max(1.0);
        let project = camera.projector(origin, radius, aspect);
        let to_px = |n: [f64; 2]| [0.5 * n[0] * px[0], 0.5 * n[1] * px[1]];
        let at = to_px(ndc);
        let (start, dir) = camera.ray(ndc, aspect);
        // How far along the view a point lies: its depth for "in front".
        let depth = |p: [f64; 3]| (DVec3::from(p) - start).dot(dir);
        let reach = PICK_PX;
        let mut found: Vec<(f64, u8, Pick)> = Vec::new();
        let want = |k: Filter| filter == Filter::Any || filter == k;
        if want(Filter::Corners) {
            for v in self.draw_corners() {
                let Some(p) = self.point(v) else { continue };
                let Some(s) = project(p).map(to_px) else {
                    continue;
                };
                if dist2(s, at).sqrt() <= reach {
                    found.push((depth(p), 0, Pick::Corner(v)));
                }
            }
        }
        if want(Filter::Edges) {
            for e in self.edges() {
                let pts = self.edge_points(e);
                let mut best: Option<(f64, f64)> = None;
                for w in pts.windows(2) {
                    let (Some(sa), Some(sb)) = (project(w[0]).map(to_px), project(w[1]).map(to_px))
                    else {
                        continue;
                    };
                    let (d, t) = seg_dist(sa, sb, at);
                    if d <= reach && best.is_none_or(|(bd, _)| d < bd) {
                        let p: [f64; 3] =
                            std::array::from_fn(|k| w[0][k] + t * (w[1][k] - w[0][k]));
                        best = Some((d, depth(p)));
                    }
                }
                if let Some((_, z)) = best {
                    found.push((z, 1, Pick::Edge(e)));
                }
            }
        }
        if want(Filter::Faces) || filter == Filter::Blocks {
            for (key, q, blocks) in self.faces() {
                let Some(c) = q
                    .map(|v| self.point(v))
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                let tris = [[0, 1, 2], [0, 2, 3]];
                let hit = tris
                    .iter()
                    .find_map(|t| ray_triangle(start, dir, c[t[0]], c[t[1]], c[t[2]]));
                if let Some(z) = hit {
                    let pick = if filter == Filter::Blocks {
                        // the block in front of the face: its first one
                        // (a shared face belongs to both; the first wins)
                        Pick::Block(blocks[0])
                    } else {
                        Pick::Face(key)
                    };
                    found.push((z, 2, pick));
                }
            }
        }
        let near = found.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
        if !near.is_finite() {
            return None;
        }
        // Items within a hundredth of the blocking's size of the nearest
        // count as one place: there the lower kind wins.
        let tol = 1e-2 * self.size().max(1e-12);
        found
            .into_iter()
            .filter(|x| x.0 <= near + tol)
            .min_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)))
            .map(|x| x.2)
    }

    /// The corners drawn: every one, loose ones too (stage M2).
    fn draw_corners(&self) -> std::ops::Range<usize> {
        0..self.file.vertices.len()
    }

    /// The diagonal of the box about the corners.
    pub fn size(&self) -> f64 {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.file.vertices {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if lo[0] > hi[0] {
            return 0.0;
        }
        (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt()
    }

    /// Select `p`: alone, or added to the selection (again: taken out).
    pub fn select(&mut self, p: Option<Pick>, add: bool) {
        match (p, add) {
            (Some(p), true) => {
                if let Some(i) = self.selection.iter().position(|x| *x == p) {
                    self.selection.remove(i);
                } else {
                    self.selection.push(p);
                }
            }
            (Some(p), false) => self.selection = vec![p],
            // A click on empty space clears, as in CAD tools; Shift keeps.
            (None, false) => self.selection.clear(),
            (None, true) => {}
        }
        self.touch();
    }

    /// What the selection's items are, for the panel and the tools.
    pub fn item_json(&self, p: Pick) -> Value {
        let f = &self.file;
        match p {
            Pick::Corner(v) => json!({
                "id": p.id(),
                "at": f.vertices.get(v),
                "tie": f.ties.get(&v),
                "blocks": f.blocks.iter().enumerate().filter(|(_, b)| b.vertices.contains(&v)).map(|(k, _)| k).collect::<Vec<_>>(),
            }),
            Pick::Edge(e) => {
                let spec = f
                    .edges
                    .iter()
                    .find(|x| x.vertices == e || x.vertices == [e[1], e[0]]);
                let pts = self.edge_points(e);
                let length: f64 = pts.windows(2).map(|w| dist3(w[0], w[1])).sum();
                json!({
                    "id": p.id(),
                    "curve": spec.map_or(json!({"kind": "line"}), |s| json!(s.curve)),
                    "distribution": spec.map_or(json!({"law": "uniform"}), |s| json!(s.distribution)),
                    "cells": self.edge_cells(e),
                    "length": length,
                })
            }
            Pick::Face(q) => {
                let faces = self.faces();
                let blocks = faces
                    .iter()
                    .find(|x| x.0 == q)
                    .map(|x| x.2.clone())
                    .unwrap_or_default();
                let patch = f
                    .patches
                    .iter()
                    .find(|pf| pf.faces.iter().any(|x| model::face_key(*x) == q))
                    .map(|pf| pf.name.clone());
                let surface = f
                    .surfaces
                    .iter()
                    .find(|s| s.faces.iter().any(|x| model::face_key(*x) == q))
                    .map(|s| s.name.clone());
                json!({"id": p.id(), "blocks": blocks, "patch": patch, "surface": surface})
            }
            Pick::Block(b) => match f.blocks.get(b) {
                Some(x) => json!({
                    "id": p.id(),
                    "corners": x.vertices,
                    "cells": x.cells,
                    "domain": x.domain,
                    "issues": self.check.issues.iter().filter(|i| i.blocks.contains(&b)).map(|i| &i.message).collect::<Vec<_>>(),
                }),
                None => Value::Null,
            },
        }
    }

    /// The cells along edge `e`: the count of the block axis it runs
    /// along in the first block that has it.
    pub fn edge_cells(&self, e: [usize; 2]) -> Option<usize> {
        self.file.blocks.iter().find_map(|b| {
            model::block_edges().into_iter().find_map(|(axis, c)| {
                let mut d = c;
                d[axis] = 1;
                let pair = edge_key(
                    b.vertices[model::corner_slot(c[0], c[1], c[2])],
                    b.vertices[model::corner_slot(d[0], d[1], d[2])],
                );
                (pair == e).then_some(b.cells[axis])
            })
        })
    }

    /// KoflCraft's own answer of `block.check` (counts, chains, faces,
    /// the class of the surfaces' edges), or why it refuses.
    pub fn koflcraft_check(&self) -> Value {
        match mesh_blocking::check(&self.file) {
            Ok(v) => v,
            Err(e) => json!({"refused": e.message}),
        }
    }

    /// The blocking as the tools list it.
    pub fn json(&self) -> Value {
        let walls: Vec<Value> = self
            .file
            .meshes
            .iter()
            .map(|(name, v, t)| json!({"surface": name, "points": v.len(), "triangles": t.len()}))
            .collect();
        json!({
            "path": self.path,
            "format_version": self.file.format_version,
            "corners": self.file.vertices.len(),
            "edges": self.edges().len(),
            "faces": self.faces().len(),
            "blocks": self.file.blocks.len(),
            "patches": self.file.patches.iter().map(|p| &p.name).collect::<Vec<_>>(),
            "surfaces": self.file.surfaces.iter().map(|s| &s.name).collect::<Vec<_>>(),
            "walls": walls,
            "notes": self.notes,
            "check": self.check,
            "selection": self.selection.iter().map(|p| self.item_json(*p)).collect::<Vec<_>>(),
            "filter": self.filter,
            "look": self.look,
            "unsaved": self.unsaved,
            "tool": self.tool,
            "ring": self.ring,
            "preview": self.preview,
            "history": self.history_json(),
        })
    }
}

/// The topology in `bytes`, or why it is none.
pub fn parse(bytes: &[u8]) -> Result<TopologyFile, String> {
    let file: TopologyFile = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if file.format != mesh_blocking::TOPOLOGY_FORMAT {
        return Err(format!(
            "format {} is not {}",
            file.format,
            mesh_blocking::TOPOLOGY_FORMAT
        ));
    }
    if !mesh_blocking::TOPOLOGY_FORMAT_VERSIONS.contains(&file.format_version.as_str()) {
        return Err(format!(
            "format version {} is not one this MurmelCraft reads ({})",
            file.format_version,
            mesh_blocking::TOPOLOGY_FORMAT_VERSIONS.join(" and ")
        ));
    }
    Ok(file)
}

/// Read the triangles of the topology's STL surfaces and surface files
/// into [`TopologyFile::meshes`], as KoflCraft's `load_meshes` does;
/// returns what could not be read. Patch maps and STEP faces come with
/// the crate's own wall reading (KoflCraft stage K3).
pub fn read_walls(file: &mut TopologyFile, dir: &Path) -> Vec<String> {
    let mut notes = Vec::new();
    let mut meshes = Vec::new();
    for s in &file.surfaces {
        let (name, patches) = match &s.shape {
            SurfaceShape::Stl {
                file: name,
                patch_map: None,
                patches,
            } => (name, patches),
            SurfaceShape::Stl {
                patch_map: Some(_), ..
            } => {
                notes.push(format!(
                    "surface {}: a patch map is not read by MurmelCraft yet (it comes with KoflCraft's wall reading, stage K3)",
                    s.name
                ));
                continue;
            }
            SurfaceShape::Step { .. } => {
                notes.push(format!(
                    "surface {}: STEP faces are not read by MurmelCraft yet (version 1 blocks STL surfaces)",
                    s.name
                ));
                continue;
            }
            _ => continue,
        };
        let path = dir.join(name);
        let read = if murmel_mesh::stl::is_stl(&path) {
            murmel_mesh::stl::read_stl_with(&path, false)
        } else {
            murmel_mesh::vtkhdf::read_vtkhdf(&path).map(|(m, _)| m)
        };
        let mesh = match read {
            Ok(m) => m,
            Err(e) => {
                notes.push(format!("surface {}: {}", s.name, e.message));
                continue;
            }
        };
        let names: Vec<(&str, Option<&str>)> = mesh
            .patches
            .iter()
            .map(|p| (p.name.as_str(), p.source_name.as_deref()))
            .collect();
        let keep = |patch: u32| {
            patches.is_empty()
                || names.get(patch as usize).is_some_and(|(n, src)| {
                    patches.iter().any(|w| w == n || Some(w.as_str()) == *src)
                })
        };
        for w in patches {
            if !names
                .iter()
                .any(|(n, src)| w == n || Some(w.as_str()) == *src)
            {
                notes.push(format!("surface {}: {name} has no patch {w}", s.name));
            }
        }
        let mut index: BTreeMap<u32, usize> = BTreeMap::new();
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for (k, poly) in mesh.boundary.iter().enumerate() {
            if poly.len() < 3 || !keep(mesh.boundary_patch.get(k).copied().unwrap_or(0)) {
                continue;
            }
            let mut id = |v: u32| {
                *index.entry(v).or_insert_with(|| {
                    points.push(v3(mesh.points[v as usize]));
                    points.len() - 1
                })
            };
            let first = id(poly[0]);
            for j in 1..poly.len() - 1 {
                let (b, c) = (id(poly[j]), id(poly[j + 1]));
                triangles.push([first, b, c]);
            }
        }
        meshes.push((s.name.clone(), points, triangles));
    }
    file.meshes = meshes;
    notes
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The distance from `p` to the segment `a`-`b` and the parameter of the
/// nearest point.
fn seg_dist(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + t * d[0], a[1] + t * d[1]];
    (dist2(p, q).sqrt(), t)
}

/// The distance along the ray to triangle `a b c` (Möller and Trumbore,
/// "Fast, minimum storage ray-triangle intersection", J. Graphics Tools
/// 2(1), 1997), from either side.
fn ray_triangle(o: DVec3, d: DVec3, a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    let (a, b, c) = (DVec3::from(a), DVec3::from(b), DVec3::from(c));
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-300 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some(t)
}

#[cfg(test)]
mod tests;
