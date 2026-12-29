//! The 2D blocks of the Blocking editor: a file of 2D blocks of
//! KoflCraft's 2D mesher (`koflcraft.section-blocks`, the `blocks.json`
//! that `kofl mesh PART PLAN --plan` writes) open beside its
//! `settings.json`, shown flat in the main view with the cells they give.
//!
//! As with the 3D blocking, MurmelCraft holds no block model of its own
//! and writes no block maths (BE-02, SW-21): the file is opened, checked
//! and meshed by [`mesh_blocking::section`], the code behind `kofl
//! section set-blocks`. This module holds the selection, tells the
//! renderer what to draw, finds what is under the pointer, and keeps the
//! steps of its changes ([`Flat::change`]) to take back.
//!
//! Blocks and corners have the numbers of KoflCraft's picture, from 1
//! (`block:4`, `corner:12`), so a number read here is the one `kofl` and
//! the picture mean.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::DVec3;
use mesh_blocking::section::blocks::BLOCKS_FORMAT;
use mesh_blocking::section::change::{Applied, Edited};
pub use mesh_blocking::section::change::{Change, SplitLine};
use murmel_mesh::{Bounds, MeshError};
use serde_json::{Value, json};

use crate::blocking::{BlockDraw, DrawLine, DrawMark, Hidden, Look, MarkShape, PICK_PX};
use crate::camera::{Camera, Projection};

/// The width of the cells' lines, as a share of that of the block edges.
const CELL_WIDTH: f32 = 0.4;
/// How far the block edges and the corner marks lie before the cells, as
/// shares of the section's size: the view looks straight at them, so it
/// shows only which is drawn over which.
const EDGES_BEFORE: f64 = 1e-3;
const MARKS_BEFORE: f64 = 2e-3;

/// The most changes that can be taken back.
const MAX_STEPS: usize = 50;

/// Whether the bytes are a file of 2D blocks.
pub fn is_flat(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes).is_ok_and(|v| v["format"] == BLOCKS_FORMAT)
}

/// A picked item, with its number in the picture (from 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlatPick {
    Corner(usize),
    Block(usize),
}

impl FlatPick {
    pub fn id(self) -> String {
        match self {
            FlatPick::Corner(n) => format!("corner:{n}"),
            FlatPick::Block(n) => format!("block:{n}"),
        }
    }
}

/// A block as the panel and the overlay show it.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatBlock {
    /// Its cells along its two directions.
    pub cells: [usize; 2],
    /// The least scaled Jacobian of its cells, and whether that is below
    /// what KoflCraft calls good.
    pub least: f64,
    pub flagged: bool,
    /// Its four corners, by their numbers.
    pub corners: Vec<usize>,
    /// Where its number stands: the middle of its cells, in the model.
    pub middle: [f64; 3],
}

/// A corner of the blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatCorner {
    /// Its coordinates in the section, and in the model.
    pub local: [f64; 2],
    pub at: [f64; 3],
    pub on_wall: bool,
    /// Moved by hand and held there.
    pub held: bool,
}

/// Where a split would run, before it is made: along lines of the cells
/// shown, one through each block it cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The share of the block's length to give KoflCraft's split.
    pub share: f64,
    pub lines: Vec<Vec<[f64; 3]>>,
}

/// The open 2D blocks.
#[derive(Clone)]
pub struct Flat {
    /// The blocks file it was opened from.
    pub path: PathBuf,
    /// The blocks with their mesh, KoflCraft's own.
    pub edited: Arc<Edited>,
    pub blocks: Vec<FlatBlock>,
    pub corners: Vec<FlatCorner>,
    pub selection: Vec<FlatPick>,
    pub look: Look,
    pub revision: u64,
    /// The projection before the view went flat, which comes back when
    /// the blocks close.
    pub projection: Projection,
    /// What the last change brought along, for the panel.
    pub notes: Vec<String>,
    /// The blocks whose cells changed with it although nobody asked for
    /// theirs: they share an edge, or a row of them.
    pub along: Vec<usize>,
    /// The bytes of the `settings.json` it was opened with.
    settings: Vec<u8>,
    /// The blocks before every change, and those taken back, the last
    /// one at the end; the blocks as they stand in the file.
    undo: Vec<Arc<Edited>>,
    redo: Vec<Arc<Edited>>,
    saved: Arc<Edited>,
}

/// What a change did, for the answer of the tool.
pub struct Changed {
    pub applied: Applied,
    /// The blocks whose cells are others now, by their new numbers: from,
    /// to. The parts of a split block are not among them.
    pub cells: Vec<(usize, [usize; 2], [usize; 2])>,
}

fn err(message: impl Into<String>) -> MeshError {
    MeshError::new("BLOCKING001", message.into())
}

fn nothing(message: &str) -> MeshError {
    MeshError::new("BLOCKING008", message.to_string())
}

impl Flat {
    /// Open the 2D blocks at `path` with the `settings.json` beside them.
    pub fn open(path: &Path, look: Look, projection: Projection) -> Result<Flat, MeshError> {
        let read = |p: &Path| {
            std::fs::read(p).map_err(|e| err(format!("{} cannot be read: {e}", p.display())))
        };
        let bytes = read(path)?;
        let beside = path.with_file_name("settings.json");
        let settings = std::fs::read(&beside).map_err(|e| {
            err(format!(
                "{} cannot be read ({e}): 2D blocks need the settings.json that kofl writes beside them, with the cell sizes and wall layers",
                beside.display()
            ))
        })?;
        let edited =
            Edited::open(&bytes, &settings).map_err(|e| err(format!("{}: {e}", path.display())))?;
        let edited = Arc::new(edited);
        let mut flat = Flat {
            path: path.to_path_buf(),
            saved: edited.clone(),
            edited,
            settings,
            notes: Vec::new(),
            along: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            blocks: Vec::new(),
            corners: Vec::new(),
            selection: Vec::new(),
            look,
            revision: 1,
            projection,
        };
        flat.read_blocks();
        Ok(flat)
    }

    /// The lists of blocks and corners from the crate's file.
    fn read_blocks(&mut self) {
        let e = &self.edited;
        let plane = e.section.plane;
        let file = &e.blocks.file;
        let list = |key: &str| file[key].as_array().cloned().unwrap_or_default();
        self.corners = list("corners")
            .iter()
            .map(|c| {
                let local = [0, 1].map(|k| c["at"][k].as_f64().unwrap_or(0.0));
                FlatCorner {
                    local,
                    at: plane.global(local, 0.0),
                    on_wall: c["on_wall"] == true,
                    held: c["held"] == true,
                }
            })
            .collect();
        let laid = e.made.blocks.as_ref().map_or(&[][..], |b| &b.laid);
        self.blocks = list("blocks")
            .iter()
            .zip(laid)
            .map(|(b, laid)| {
                let nodes = laid.quads.iter().flat_map(|&q| &e.mesh.cells[q]);
                let (mut sum, mut n) = ([0.0; 2], 0.0);
                for &v in nodes {
                    let p = e.mesh.nodes[v];
                    sum = [sum[0] + p[0], sum[1] + p[1]];
                    n += 1.0;
                }
                let middle = sum.map(|x| x / f64::max(n, 1.0));
                FlatBlock {
                    cells: laid.cells,
                    least: laid.least,
                    flagged: b["grade"] == "flagged",
                    corners: b["corners"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|c| c.as_u64().map(|c| c as usize + 1))
                        .collect(),
                    middle: plane.global(middle, 0.0),
                }
            })
            .collect();
    }

    /// Change the blocks ([`Change`], numbers as shown) and mesh them
    /// again, one step to take back; refused whole, with the blocks as
    /// they were (BLOCKING011).
    pub fn change(&mut self, changes: &[Change]) -> Result<Changed, MeshError> {
        let (edited, applied) = self
            .edited
            .change(changes)
            .map_err(|e| MeshError::new("BLOCKING011", e.to_string()))?;
        self.undo.push(self.edited.clone());
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
        let renumbered = !applied.cut.is_empty() || !applied.deleted.is_empty();
        self.put(Arc::new(edited), renumbered);
        let cells: Vec<_> = applied
            .of
            .iter()
            .zip(&self.blocks)
            .enumerate()
            .filter(|(_, (was, _))| !applied.cut.contains(was))
            .map(|(k, (&was, b))| (k + 1, applied.before[was], b.cells))
            .filter(|(_, from, to)| from != to)
            .collect();
        self.notes.clone_from(&applied.notes);
        let asked = |n: usize| {
            changes
                .iter()
                .any(|c| matches!(c, Change::Cells { block, .. } if *block == n))
        };
        self.along = cells
            .iter()
            .map(|c| c.0)
            .filter(|&n| !asked(applied.of[n - 1] + 1))
            .collect();
        Ok(Changed { applied, cells })
    }

    /// Show other blocks; with new numbers nothing stays selected.
    fn put(&mut self, edited: Arc<Edited>, renumbered: bool) {
        self.edited = edited;
        self.read_blocks();
        if renumbered {
            self.selection.clear();
        }
        self.notes.clear();
        self.along.clear();
        self.touch();
    }

    /// Take the last change back.
    pub fn undo(&mut self) -> Result<(), MeshError> {
        let before = self.undo.pop().ok_or_else(|| nothing("nothing to undo"))?;
        self.redo.push(self.edited.clone());
        self.walk(before);
        Ok(())
    }

    /// Make the change taken back last again.
    pub fn redo(&mut self) -> Result<(), MeshError> {
        let after = self.redo.pop().ok_or_else(|| nothing("nothing to redo"))?;
        self.undo.push(self.edited.clone());
        self.walk(after);
        Ok(())
    }

    fn walk(&mut self, to: Arc<Edited>) {
        let renumbered = (to.blocks.file["blocks"].as_array().map(Vec::len)
            != Some(self.blocks.len()))
            || to.blocks.file["corners"].as_array().map(Vec::len) != Some(self.corners.len());
        self.put(to, renumbered);
    }

    /// How many changes can be taken back, and made again.
    pub fn steps(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// Whether the blocks are others than those in the file.
    pub fn unsaved(&self) -> bool {
        !Arc::ptr_eq(&self.edited, &self.saved)
    }

    /// Write the blocks to `path`, their picture beside it (`blocks.svg`
    /// of a `blocks.json`), and in another folder, made if it is not
    /// there, the settings they need.
    /// Gives the files written.
    pub fn save(&mut self, path: &Path) -> Result<Vec<PathBuf>, MeshError> {
        let failed = |m: String| MeshError::new("BLOCKING005", m);
        let text = self.edited.text().map_err(|e| failed(e.to_string()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| failed(format!("{} cannot be made: {e}", dir.display())))?;
        }
        let mut files = Vec::new();
        let mut write = |p: PathBuf, bytes: &[u8]| {
            std::fs::write(&p, bytes)
                .map_err(|e| failed(format!("{} cannot be written: {e}", p.display())))?;
            files.push(p);
            Ok::<_, MeshError>(())
        };
        let settings = path.with_file_name("settings.json");
        match std::fs::read(&settings) {
            Ok(there) if there == self.settings => {}
            Ok(_) => {
                return Err(failed(format!(
                    "{} belongs to other blocks; save into another folder",
                    settings.display()
                )));
            }
            Err(_) => write(settings, &self.settings)?,
        }
        write(path.to_path_buf(), &text)?;
        if self.unsaved() || path != self.path {
            let picture = self.edited.blocks.picture.as_bytes();
            write(path.with_extension("svg"), picture)?;
        }
        self.path = path.to_path_buf();
        self.saved = self.edited.clone();
        self.touch();
        Ok(files)
    }

    /// The diagonal of the section.
    pub fn size(&self) -> f64 {
        let b = self.bounds();
        DVec3::from(b.max).distance(DVec3::from(b.min))
    }

    /// How many cells the section has, those of the wall layers included.
    pub fn cells(&self) -> usize {
        self.edited.mesh.cells.len()
    }

    /// The unit of the coordinates.
    pub fn unit(&self) -> &'static str {
        self.edited.section.units.name()
    }

    pub fn has(&self, p: FlatPick) -> bool {
        match p {
            FlatPick::Corner(n) => (1..=self.corners.len()).contains(&n),
            FlatPick::Block(n) => (1..=self.blocks.len()).contains(&n),
        }
    }

    /// The item an id names, if it is one of these.
    pub fn parse(&self, id: &str) -> Option<FlatPick> {
        let (kind, n) = id.split_once(':')?;
        let n = n.trim().parse().ok()?;
        let p = match kind {
            "corner" => FlatPick::Corner(n),
            "block" => FlatPick::Block(n),
            _ => return None,
        };
        self.has(p).then_some(p)
    }

    /// Select `p`, or with `add` add it (an item already in is taken
    /// out); nothing without `add` clears the selection.
    pub fn select(&mut self, p: Option<FlatPick>, add: bool) {
        let in_it = p.is_some_and(|p| self.selection.contains(&p));
        if !add {
            self.selection.clear();
        }
        if let Some(p) = p {
            if add && in_it {
                self.selection.retain(|q| *q != p);
            } else {
                self.selection.push(p);
            }
        }
        self.touch();
    }

    /// Something drawn changed.
    pub fn touch(&mut self) {
        self.revision += 1;
    }

    /// The box about the section.
    pub fn bounds(&self) -> Bounds {
        let plane = self.edited.section.plane;
        let mut b = Bounds::empty();
        for p in &self.edited.mesh.nodes {
            b.add(plane.global(*p, 0.0));
        }
        b
    }

    /// Turn `camera` straight to the section, u to the right and v up, in
    /// parallel projection. Its target and distance stay, so panning and
    /// zooming do.
    pub fn straighten(&self, camera: &mut Camera) {
        let plane = self.edited.section.plane;
        let (u, n) = (DVec3::from(plane.u), DVec3::from(plane.normal));
        camera.projection = Projection::Orthographic;
        if (camera.to_eye() - n).length() > 1e-9 || (camera.basis().0 - u).length() > 1e-9 {
            camera.set_frame_from(u, n);
        }
    }

    /// What the renderer draws: the cells as thin lines, over them the
    /// edges of the blocks and over those the corner marks; a selected
    /// block with its cells in the selection's colour.
    pub fn draw(&self, tokens: &crate::theme::Tokens) -> BlockDraw {
        let f = &tokens.mesh.field;
        let (edge, corner) = (f.block_edge.linear(), f.block_corner.linear());
        let (cells, sel) = (f.outline.linear(), tokens.mesh.selection.linear());
        let e = &self.edited;
        let plane = e.section.plane;
        let nodes = &e.mesh.nodes;
        let b = self.bounds();
        let size = self.size();
        let (over_cells, over_edges) = (EDGES_BEFORE * size, MARKS_BEFORE * size);
        let laid = e.made.blocks.as_ref().map_or(&[][..], |b| &b.laid);
        let lit = |k: usize| self.selection.contains(&FlatPick::Block(k + 1));

        // every line between two cells once, lit when a selected block
        // has it
        let mut in_lit = vec![false; e.mesh.cells.len()];
        for (_, b) in laid.iter().enumerate().filter(|(k, _)| lit(*k)) {
            b.quads.iter().for_each(|&q| in_lit[q] = true);
        }
        let mut thin = std::collections::BTreeMap::new();
        for (c, cell) in e.mesh.cells.iter().enumerate() {
            for (k, &a) in cell.iter().enumerate() {
                let b = cell[(k + 1) % cell.len()];
                *thin.entry((a.min(b), a.max(b))).or_insert(false) |= in_lit[c];
            }
        }
        let line = |a: usize, b: usize, height: f64, selected: bool, plain, width| DrawLine {
            a: plane.global(nodes[a], height),
            b: plane.global(nodes[b], height),
            color: if selected { sel } else { plain },
            selected,
            width,
        };
        let mut lines: Vec<DrawLine> = thin
            .into_iter()
            .map(|((a, b), on)| line(a, b, 0.0, on, cells, CELL_WIDTH))
            .collect();
        for on in [false, true] {
            for (_, b) in laid.iter().enumerate().filter(|(k, _)| lit(*k) == on) {
                for w in b.sides.iter().flat_map(|s| s.windows(2)) {
                    lines.push(line(w[0], w[1], over_cells, on, edge, 1.0));
                }
            }
        }
        let marks = self
            .corners
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let selected = self.selection.contains(&FlatPick::Corner(k + 1));
                DrawMark {
                    at: plane.global(c.local, over_edges),
                    color: if selected { sel } else { corner },
                    selected,
                    shape: if c.on_wall {
                        MarkShape::Wall
                    } else {
                        MarkShape::Free
                    },
                    loose: false,
                    hover: false,
                }
            })
            .collect();
        BlockDraw {
            lines,
            marks,
            lo: b.min,
            hi: b.max,
            // no depth in a flat view: nothing hidden, faded or haloed
            look: Look {
                hidden: Hidden::Off,
                fade: 0.0,
                halos: false,
                rock: false,
                ..self.look
            },
            revision: self.revision,
        }
    }

    /// The item under `ndc` (-1..1, y up) of a viewport `px` pixels wide
    /// and high: the nearest corner within [`PICK_PX`], else the block.
    pub fn pick(&self, camera: &Camera, ndc: [f64; 2], px: [f64; 2]) -> Option<FlatPick> {
        let aspect = px[0].max(1.0) / px[1].max(1.0);
        let project = camera.projector([0.0; 3], 1.0, aspect);
        let nearest = self
            .corners
            .iter()
            .enumerate()
            .filter_map(|(k, c)| {
                let s = project(c.at)?;
                let d = (0.5 * (s[0] - ndc[0]) * px[0]).hypot(0.5 * (s[1] - ndc[1]) * px[1]);
                (d <= PICK_PX).then_some((k, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = nearest {
            return Some(FlatPick::Corner(k + 1));
        }
        let at = self.under(camera, ndc, aspect)?;
        self.block_at(at).map(FlatPick::Block)
    }

    /// The block that has a place of the section in one of its cells.
    pub fn block_at(&self, at: [f64; 2]) -> Option<usize> {
        let e = &self.edited;
        let laid = &e.made.blocks.as_ref()?.laid;
        laid.iter()
            .position(|b| {
                b.quads.iter().any(|&q| {
                    let corners: Vec<[f64; 2]> =
                        e.mesh.cells[q].iter().map(|&v| e.mesh.nodes[v]).collect();
                    inside(&corners, at)
                })
            })
            .map(|k| k + 1)
    }

    /// Where a split of a block runs, nearest to `at` or in the middle:
    /// on a second line of the cells, as KoflCraft splits, and with `row`
    /// on through the blocks beside it until a wall, free quads or a
    /// corner where a line of the blocks goes on. None when the block has
    /// too few cells there to be split.
    pub fn cut(
        &self,
        block: usize,
        line: SplitLine,
        at: Option<[f64; 2]>,
        row: bool,
    ) -> Option<Cut> {
        let laid = &self.edited.made.blocks.as_ref()?.laid;
        let d = usize::from(line == SplitLine::Along);
        let b = block.checked_sub(1)?;
        let pairs = laid.get(b)?.cells[d] / 2;
        if pairs < 2 {
            return None;
        }
        let node = |v: usize| self.edited.mesh.nodes[v];
        let rows = self.rows(b)?;
        let through = |rows: &[Vec<usize>], d: usize, k: usize| -> Vec<usize> {
            match d {
                0 => rows.iter().map(|r| r[k]).collect(),
                _ => rows[k].clone(),
            }
        };
        let k = match at {
            None => (0.5 * pairs as f64).round() as usize,
            Some(at) => {
                let off = |k: usize| {
                    through(&rows, d, 2 * k)
                        .windows(2)
                        .map(|w| off_segment(at, node(w[0]), node(w[1])))
                        .fold(f64::INFINITY, f64::min)
                };
                (1..pairs).min_by(|&a, &b| off(a).total_cmp(&off(b)))?
            }
        };
        let first = through(&rows, d, 2 * k);
        let mut done = vec![(b, d, 2 * k)];
        let mut ends = vec![first[0], first[first.len() - 1]];
        let mut lines = vec![first];
        while row && let Some(end) = ends.pop() {
            // the block the line goes on into: it has the end inside one
            // of its sides
            let next = laid.iter().enumerate().find_map(|(b, block)| {
                block.sides.iter().enumerate().find_map(|(s, side)| {
                    let k = side[1..side.len() - 1].iter().position(|&v| v == end)? + 1;
                    let k = if s < 2 { k } else { side.len() - 1 - k };
                    (!done.contains(&(b, s % 2, k))).then_some((b, s % 2, k))
                })
            });
            let Some((b, d, k)) = next else { continue };
            let nodes = through(&self.rows(b)?, d, k);
            let (from, to) = (nodes[0], nodes[nodes.len() - 1]);
            ends.push(if from == end { to } else { from });
            done.push((b, d, k));
            lines.push(nodes);
        }
        let plane = self.edited.section.plane;
        Some(Cut {
            share: k as f64 / pairs as f64,
            lines: lines
                .iter()
                .map(|l| l.iter().map(|&v| plane.global(node(v), 0.0)).collect())
                .collect(),
        })
    }

    /// The nodes of a block (from 0) in rows, from its side 0 to its
    /// side 2.
    fn rows(&self, block: usize) -> Option<Vec<Vec<usize>>> {
        let e = &self.edited;
        let b = e.made.blocks.as_ref()?.laid.get(block)?;
        // the two nodes across the cell that walks along an edge this way
        let mut across = std::collections::HashMap::new();
        for &q in &b.quads {
            let c = &e.mesh.cells[q];
            for k in 0..c.len() {
                let [a, b, c, d] = [0, 1, 2, 3].map(|i| c[(k + i) % c.len()]);
                across.insert((a, b), (d, c));
            }
        }
        let mut rows = vec![b.sides[0].clone()];
        for _ in 0..b.cells[1] {
            let mut next = Vec::new();
            for w in rows.last()?.windows(2) {
                let &(left, right) = across.get(&(w[0], w[1]))?;
                if next.is_empty() {
                    next.push(left);
                }
                next.push(right);
            }
            rows.push(next);
        }
        Some(rows)
    }

    /// Where the pointer meets the section's plane, in its coordinates.
    pub fn under(&self, camera: &Camera, ndc: [f64; 2], aspect: f64) -> Option<[f64; 2]> {
        let plane = self.edited.section.plane;
        let (start, dir) = camera.ray(ndc, aspect);
        let n = DVec3::from(plane.normal);
        let along = dir.dot(n);
        if along.abs() < 1e-9 {
            return None;
        }
        let t = (DVec3::from(plane.origin) - start).dot(n) / along;
        Some(plane.local((start + dir * t).into()).0)
    }

    /// What is known of one item.
    pub fn item_json(&self, p: FlatPick) -> Value {
        match p {
            FlatPick::Corner(n) => {
                let c = &self.corners[n - 1];
                json!({"id": p.id(), "at": c.local, "on_wall": c.on_wall, "held": c.held})
            }
            FlatPick::Block(n) => {
                let b = &self.blocks[n - 1];
                json!({
                    "id": p.id(),
                    "cells": b.cells,
                    "corners": b.corners,
                    "least_scaled_jacobian": b.least,
                    "grade": if b.flagged { "flagged" } else { "good" },
                })
            }
        }
    }

    /// The 2D blocks as the tools answer them.
    pub fn json(&self) -> Value {
        json!({
            "kind": "2d",
            "path": self.path,
            "units": self.unit(),
            "blocks": self.blocks.len(),
            "corners": self.corners.len(),
            "summary": self.edited.blocks.summary,
            "unsaved": self.unsaved(),
            "undo_steps": self.undo.len(),
            "redo_steps": self.redo.len(),
            "selection": self.selection.iter().map(|p| self.item_json(*p)).collect::<Vec<_>>(),
        })
    }
}

/// How far a point lies from a segment.
fn off_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(f64::MIN_POSITIVE);
    let t = t.clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Whether `p` lies in the convex cell or on its rim.
fn inside(cell: &[[f64; 2]], p: [f64; 2]) -> bool {
    (0..cell.len()).all(|k| {
        let (a, b) = (cell[k], cell[(k + 1) % cell.len()]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
    })
}

impl std::fmt::Debug for Flat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flat")
            .field("path", &self.path)
            .field("blocks", &self.blocks.len())
            .field("corners", &self.corners.len())
            .field("selection", &self.selection)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant (split preview): the lines [`Flat::cut`] shows are where
    /// KoflCraft then splits: for every block, both ways, alone and
    /// through its row, a line for each block it cuts, and an end of the
    /// first line at a new corner. Breaks when the preview runs on where
    /// KoflCraft stops (or stops early), or its share names another line
    /// than the one shown; the window tests click one entry only.
    #[test]
    fn a_split_runs_where_it_was_shown() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/blocking/duct2d/blocks.json");
        let flat = Flat::open(&path, Look::default(), Projection::Orthographic).unwrap();
        let (mut made, mut rows) = (0, 0);
        for block in 1..=flat.blocks.len() {
            // off the middle, so that the share matters
            let [a, b] = [0, 1].map(|k| flat.corners[flat.blocks[block - 1].corners[k] - 1].local);
            let m = flat
                .edited
                .section
                .plane
                .local(flat.blocks[block - 1].middle)
                .0;
            let at = [0, 1].map(|k| 0.6 * m[k] + 0.3 * a[k] + 0.1 * b[k]);
            for line in [SplitLine::Across, SplitLine::Along] {
                for row in [false, true] {
                    let split = |at| Change::Split {
                        block,
                        line,
                        at,
                        row,
                    };
                    let Some(cut) = flat.cut(block, line, Some(at), row) else {
                        assert!(flat.clone().change(&[split(None)]).is_err());
                        continue;
                    };
                    let mut after = flat.clone();
                    // a part can come out too poor
                    let Ok(done) = after.change(&[split(Some(cut.share))]) else {
                        continue;
                    };
                    assert_eq!(done.applied.cut.len(), cut.lines.len(), "{block} {line:?}");
                    let end = DVec3::from(cut.lines[0][0]);
                    let off = after
                        .corners
                        .iter()
                        .map(|c| end.distance(c.at.into()))
                        .fold(f64::INFINITY, f64::min);
                    assert!(off < 0.02 * flat.size(), "{block} {line:?}: {off}");
                    made += 1;
                    rows += usize::from(cut.lines.len() > 1);
                }
            }
        }
        assert!(made >= 20 && rows >= 5, "{made} splits, {rows} of rows");
    }
}
