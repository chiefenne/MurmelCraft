//! A porous structure shown live in the viewport (plan "Porous structures
//! in a housing", stage 2; PS-36 to PS-39): a TPMS lattice or a honeycomb
//! of KoflCraft's file `koflcraft.porous` 1.0, drawn by a ray cast of its
//! solid field on the GPU, and its exact surface on demand.
//!
//! The field is KoflCraft's own: the crate `mesh-porous` reads and checks
//! the file, gives the field on the CPU (`Zone::solid_at`) and writes the
//! WGSL of the same field for the preview (`mesh_porous::wgsl`), so the
//! picture and the mesh KoflCraft makes come from one definition. Nothing
//! here computes the field itself.
//!
//! The structure is drawn in the numbers of its file (a 5 mm cell spans
//! 5 units), relative to the open mesh's surface origin like everything
//! else the renderer draws, so a housing written in the same units sits
//! around it.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

pub use mesh_porous;

use mesh_porous::file::{FormName, GeneratorSpec, Size2, Size3};
use mesh_porous::{CellRequest, CellShape, Generator, Issue, PorousFile, Structure, TpmsType};
use serde::Deserialize;

/// Numbers in the preview's uniform `Porous`.
pub const PARAMS: usize = mesh_porous::wgsl::PARAMS;

/// Unit cells shown along each lattice axis, at most.
pub const MAX_CELLS: u32 = 16;

/// The open porous structure.
#[derive(Clone, Debug)]
pub struct Porous {
    /// The file it was read from or saved to last; `None` for a new one.
    pub path: Option<PathBuf>,
    /// Whether it changed since it was read or saved.
    pub changed: bool,
    pub file: PorousFile,
    pub structure: Structure,
    /// The zone shown (stage 2 shows one).
    pub zone: usize,
    /// Unit cells shown along each lattice axis (honeycombs: z counts
    /// channel lengths of the longer pitch).
    pub cells: [u32; 3],
    pub shown: bool,
    /// The WGSL of the zone's field and an id of it, so the renderer
    /// builds its pipeline again only when the code changes.
    pub code: Arc<str>,
    pub code_id: u64,
    /// The wall and level a form change left out, so switching back
    /// finds them again.
    kept_wall: Option<f64>,
    kept_level: Option<f64>,
}

/// What the renderer needs for one frame of the preview.
#[derive(Clone, Debug, PartialEq)]
pub struct PorousDraw {
    pub code: Arc<str>,
    pub code_id: u64,
    /// The uniform `Porous` of the generated code
    /// ([`mesh_porous::wgsl::params`]).
    pub params: [f32; PARAMS],
    /// The box shown, in the lattice frame.
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Subtracted from the file's coordinates to draw them: the surface
    /// origin of the open mesh (zero without one).
    pub shift: [f32; 3],
    /// The box's eight corners as drawn (relative to `shift`).
    pub corners: [[f32; 3]; 8],
    /// The walls' linear colour.
    pub color: [f32; 3],
    /// The sheet form shows its open wall with both sides; a surface
    /// form has no inside (2), the others close it at the box (0, 1).
    pub form: u32,
    /// Clip planes that cut geometries (`[n, d]` relative to `shift`).
    pub clips: Vec<[f32; 4]>,
    /// What the walls are made of ([`crate::look`]).
    pub material: crate::look::Material,
}

/// Why a structure was not made or changed: the checked file's issues.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused(pub Vec<Issue>);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let lines: Vec<String> = self.0.iter().map(ToString::to_string).collect();
        f.write_str(&lines.join("; "))
    }
}

impl Porous {
    /// A structure from the text of a file.
    pub fn from_text(text: &str, path: Option<PathBuf>) -> Result<Self, Refused> {
        let file = mesh_porous::parse(text).map_err(Refused)?;
        let structure = mesh_porous::check(&file).map_err(Refused)?;
        let mut p = Porous {
            path,
            changed: false,
            file,
            structure,
            zone: 0,
            cells: [2, 2, 2],
            shown: true,
            code: Arc::from(""),
            code_id: 0,
            kept_wall: None,
            kept_level: None,
        };
        p.cells = p.default_cells();
        p.recode();
        Ok(p)
    }

    /// A new structure of a family (`tpms` or `honeycomb`) from
    /// KoflCraft's starter file.
    pub fn starter(family: &str) -> Option<Self> {
        let text = mesh_porous::starter(family)?;
        Self::from_text(text, None).ok()
    }

    /// Two cells each way for a lattice; a honeycomb shows a block of
    /// channels four pitches across and one long.
    fn default_cells(&self) -> [u32; 3] {
        match self.generator() {
            Some(Generator::Honeycomb(_)) => [4, 4, 1],
            _ => [2, 2, 2],
        }
    }

    pub fn zone(&self) -> Option<&mesh_porous::Zone> {
        self.structure.zones.get(self.zone)
    }

    pub fn generator(&self) -> Option<&Generator> {
        self.zone().map(|z| &z.generator)
    }

    /// `tpms` or `honeycomb`.
    pub fn family(&self) -> &'static str {
        self.generator().map_or("tpms", Generator::family)
    }

    /// The file as text (`porous.save`).
    pub fn text(&self) -> Result<String, Issue> {
        mesh_porous::write(&self.file)
    }

    fn recode(&mut self) {
        let code = self
            .zone()
            .map(mesh_porous::wgsl::shader)
            .unwrap_or_default();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        code.hash(&mut h);
        self.code_id = h.finish();
        self.code = Arc::from(code);
    }

    /// The box shown, in the lattice frame: the cells asked for, as
    /// `porous.cell` and `porous.surface` cut them.
    pub fn request(&self, resolution: usize) -> CellRequest {
        let cells = self.cells.map(|c| c.clamp(1, MAX_CELLS) as usize);
        let length = match self.generator() {
            Some(Generator::Honeycomb(h)) => {
                let p = h.period();
                Some(p[0].max(p[1]) * cells[2] as f64)
            }
            _ => None,
        };
        CellRequest {
            cells,
            resolution,
            length,
        }
    }

    /// The lattice box shown.
    pub fn bounds_local(&self) -> Option<([f64; 3], [f64; 3])> {
        let g = self.generator()?;
        let grid = mesh_porous::plan(g, &self.request(4)).ok()?;
        Some((grid.lo, grid.hi))
    }

    /// The box's corners in the file's coordinates.
    pub fn corners(&self) -> Option<[[f64; 3]; 8]> {
        let (lo, hi) = self.bounds_local()?;
        let z = self.zone()?;
        Some(std::array::from_fn(|i| {
            let q = [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] });
            z.frame.to_world(q)
        }))
    }

    /// The box around the structure in the file's coordinates.
    pub fn bounds(&self) -> Option<murmel_mesh::Bounds> {
        let mut b = murmel_mesh::Bounds::empty();
        for c in self.corners()? {
            b.add(c);
        }
        Some(b)
    }

    /// Apply `change` to the zone shown. The file is checked as KoflCraft
    /// checks it; a change it refuses leaves the structure as it was.
    pub fn apply(&mut self, change: &Change) -> Result<(), Refused> {
        if let Some(c) = change.cells
            && c.iter().any(|&n| n == 0 || n > MAX_CELLS)
        {
            return Err(Refused(vec![Issue {
                place: "cells".into(),
                message: format!("must be 1 to {MAX_CELLS} along each axis"),
            }]));
        }
        if let Some(on) = change.shown {
            self.shown = on;
        }
        let mut file = self.file.clone();
        let (mut kept_wall, mut kept_level) = (self.kept_wall, self.kept_level);
        let family_changed = {
            let Some(zone) = file.zones.get_mut(self.zone) else {
                return Err(Refused(vec![Issue {
                    place: "zone".into(),
                    message: "the file has no zone to change".into(),
                }]));
            };
            let mut switched = false;
            if let Some(f) = change.family.as_deref()
                && f != family_of(&zone.generator)
            {
                let Some(text) = mesh_porous::starter(f) else {
                    return Err(Refused(vec![Issue {
                        place: "family".into(),
                        message: format!("is \"{f}\", use \"tpms\" or \"honeycomb\""),
                    }]));
                };
                let starter = mesh_porous::parse(text).map_err(Refused)?;
                if let Some(z) = starter.zones.into_iter().next() {
                    zone.generator = z.generator;
                    switched = true;
                }
            }
            match &mut zone.generator {
                GeneratorSpec::Tpms(t) => {
                    apply_tpms(t, change, &mut kept_wall, &mut kept_level);
                }
                GeneratorSpec::Honeycomb(h) => apply_honeycomb(h, change),
            }
            switched
        };
        let structure = mesh_porous::check(&file).map_err(Refused)?;
        let edited = file != self.file;
        self.file = file;
        self.structure = structure;
        self.kept_wall = kept_wall;
        self.kept_level = kept_level;
        if family_changed {
            self.cells = self.default_cells();
        }
        if let Some(c) = change.cells {
            self.cells = c;
        }
        if edited {
            self.changed = true;
            self.recode();
        }
        Ok(())
    }

    /// What the renderer draws, `shift` being the surface origin of the
    /// open mesh; `None` while hidden.
    pub fn drawn(
        &self,
        shift: [f64; 3],
        color: [f32; 3],
        clips: Vec<[f32; 4]>,
    ) -> Option<PorousDraw> {
        if !self.shown {
            return None;
        }
        let zone = self.zone()?;
        let (lo, hi) = self.bounds_local()?;
        let corners = self.corners()?;
        let mut params = mesh_porous::wgsl::params(zone);
        // The frame's origin as drawn: the uniform's origin row.
        for k in 0..3 {
            params[24 + k] = (zone.frame.origin[k] - shift[k]) as f32;
        }
        let form = match &zone.generator {
            Generator::Tpms(t) => match t.form {
                mesh_porous::tpms::Form::Sheet { .. } => 0,
                mesh_porous::tpms::Form::Network { .. } => 1,
                mesh_porous::tpms::Form::Surface => 2,
            },
            Generator::Honeycomb(_) => 0,
        };
        Some(PorousDraw {
            code: self.code.clone(),
            code_id: self.code_id,
            params,
            lo: lo.map(|v| v as f32),
            hi: hi.map(|v| v as f32),
            shift: shift.map(|v| v as f32),
            corners: corners.map(|c| [0, 1, 2].map(|k| (c[k] - shift[k]) as f32)),
            color,
            form,
            clips,
            material: crate::look::Material::default(),
        })
    }

    /// The exact surface of the cells shown, in the file's coordinates:
    /// KoflCraft's unit cell (`porous.cell`), its corners carried out of
    /// the lattice frame.
    pub fn surface(&self, resolution: usize) -> Result<mesh_porous::UnitCell, String> {
        let zone = self.zone().ok_or("the structure has no zone")?;
        let mut cell =
            mesh_porous::unit_cell(zone, self.structure.units, &self.request(resolution))
                .map_err(|e| e.to_string())?;
        for v in &mut cell.surface.vertices {
            *v = zone.frame.to_world(*v);
        }
        Ok(cell)
    }
}

fn family_of(g: &GeneratorSpec) -> &'static str {
    match g {
        GeneratorSpec::Tpms(_) => "tpms",
        GeneratorSpec::Honeycomb(_) => "honeycomb",
    }
}

/// A change of the zone shown (`porous.set`): every field left out stays.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// `tpms` or `honeycomb`: another family starts from its starter.
    #[serde(default)]
    pub family: Option<String>,
    /// TPMS: the type (`formula` needs `formula`).
    #[serde(default, rename = "type")]
    pub kind: Option<TpmsType>,
    /// TPMS: your own formula; sets the type to `formula`.
    #[serde(default)]
    pub formula: Option<String>,
    #[serde(default)]
    pub form: Option<FormName>,
    /// TPMS: cell size, one number or three.
    #[serde(default)]
    pub cell: Option<Size3>,
    /// TPMS sheet or honeycomb: the wall thickness in file units.
    #[serde(default)]
    pub wall: Option<f64>,
    /// TPMS network: the level.
    #[serde(default)]
    pub level: Option<f64>,
    /// Honeycomb: the cell shape.
    #[serde(default)]
    pub shape: Option<CellShape>,
    /// Honeycomb: cells per square inch (in place of `pitch`).
    #[serde(default)]
    pub cpsi: Option<f64>,
    /// Honeycomb: the pitch (in place of `cpsi`); two numbers for a
    /// rectangle.
    #[serde(default)]
    pub pitch: Option<Size2>,
    /// Honeycomb rectangle given by cpsi: x side over y side.
    #[serde(default)]
    pub aspect: Option<f64>,
    /// Honeycomb: the wall in mil (in place of `wall`).
    #[serde(default)]
    pub wall_mil: Option<f64>,
    /// Honeycomb: the corner radius in the channels.
    #[serde(default)]
    pub fillet: Option<f64>,
    /// Unit cells shown along each lattice axis.
    #[serde(default)]
    pub cells: Option<[u32; 3]>,
    #[serde(default)]
    pub shown: Option<bool>,
}

fn apply_tpms(
    t: &mut mesh_porous::file::TpmsSpec,
    c: &Change,
    kept_wall: &mut Option<f64>,
    kept_level: &mut Option<f64>,
) {
    if let Some(k) = c.kind {
        t.kind = k;
        if k != TpmsType::Formula {
            t.formula = None;
        }
    }
    if let Some(f) = &c.formula {
        t.kind = TpmsType::Formula;
        t.formula = Some(f.clone());
    }
    if let Some(cell) = c.cell {
        t.cell = cell;
    }
    if let Some(form) = c.form
        && form != t.form
    {
        // Each form keeps only what it reads: the rest is kept aside.
        if let Some(w) = t.wall.take() {
            *kept_wall = Some(w);
        }
        if let Some(l) = t.level.take() {
            *kept_level = Some(l);
        }
        match form {
            FormName::Sheet => {
                let small = t.cell.get().into_iter().fold(f64::INFINITY, f64::min);
                t.wall = Some(kept_wall.unwrap_or(0.08 * small));
            }
            FormName::Network => t.level = Some(kept_level.unwrap_or(0.0)),
            FormName::Surface => {}
        }
        t.form = form;
    }
    if let Some(w) = c.wall {
        t.wall = Some(w);
    }
    if let Some(l) = c.level {
        t.level = Some(l);
    }
}

fn apply_honeycomb(h: &mut mesh_porous::file::HoneycombSpec, c: &Change) {
    if let Some(shape) = c.shape {
        let was_rect = h.shape == CellShape::Rectangle;
        h.shape = shape;
        let rect = shape == CellShape::Rectangle;
        match (was_rect, rect) {
            (false, true) => {
                // A rectangle needs two pitches, or an aspect with cpsi.
                if let Some(Size2::One(p)) = h.pitch {
                    h.pitch = Some(Size2::Two([2.0 * p, p]));
                } else if h.cpsi.is_some() {
                    h.aspect = Some(h.aspect.unwrap_or(2.0));
                }
            }
            (true, false) => {
                h.aspect = None;
                if let Some(Size2::Two(p)) = h.pitch {
                    h.pitch = Some(Size2::One(p[0].min(p[1])));
                }
            }
            _ => {}
        }
    }
    if let Some(v) = c.cpsi {
        h.cpsi = Some(v);
        h.pitch = None;
        if h.shape == CellShape::Rectangle && h.aspect.is_none() {
            h.aspect = Some(2.0);
        }
    }
    if let Some(p) = c.pitch {
        h.pitch = Some(p);
        h.cpsi = None;
        h.aspect = None;
    }
    if let Some(a) = c.aspect {
        h.aspect = Some(a);
    }
    if let Some(w) = c.wall {
        h.wall = Some(w);
        h.wall_mil = None;
    }
    if let Some(w) = c.wall_mil {
        h.wall_mil = Some(w);
        h.wall = None;
    }
    if let Some(f) = c.fillet {
        h.fillet = Some(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: both starters open, with the default cells each shows
    /// and a box of that many periods, so `porous.new` always draws.
    #[test]
    fn the_starters_open_with_their_cells() {
        let t = Porous::starter("tpms").expect("tpms");
        assert_eq!((t.family(), t.cells), ("tpms", [2, 2, 2]));
        let (lo, hi) = t.bounds_local().expect("box");
        assert_eq!((lo, hi), ([0.0; 3], [10.0; 3]));
        assert!(t.code.contains("fn porous_raw") && t.code_id != 0);
        let h = Porous::starter("honeycomb").expect("honeycomb");
        assert_eq!((h.family(), h.cells), ("honeycomb", [4, 4, 1]));
        let (_, hi) = h.bounds_local().expect("box");
        // 400 cpsi: a 1.27 mm pitch; four across, one pitch long.
        assert!((hi[0] - 4.0 * 1.27).abs() < 1e-9, "{hi:?}");
        assert!((hi[2] - 1.27).abs() < 1e-9, "{hi:?}");
        assert!(Porous::starter("foam").is_none());
    }

    /// Invariant: a change the file's check refuses leaves the structure
    /// as it was and says why; one it takes marks it changed and gives
    /// new code only when the field's formula changed. A sheet wall of
    /// half a cell is not a wall.
    #[test]
    fn changes_are_checked_like_the_file() {
        let mut p = Porous::starter("tpms").expect("tpms");
        let before = p.file.clone();
        let code = p.code_id;
        let e = p
            .apply(&Change {
                wall: Some(3.0),
                ..Change::default()
            })
            .expect_err("refused");
        assert!(e.to_string().contains("wall"), "{e}");
        assert_eq!((&p.file, p.changed), (&before, false));
        p.apply(&Change {
            wall: Some(0.8),
            ..Change::default()
        })
        .expect("wall");
        assert!(p.changed);
        assert_eq!(p.code_id, code, "the wall is a uniform, not code");
        p.apply(&Change {
            kind: Some(TpmsType::SchwarzP),
            ..Change::default()
        })
        .expect("type");
        assert_ne!(p.code_id, code);
        assert!(
            p.apply(&Change {
                cells: Some([0, 1, 1]),
                ..Change::default()
            })
            .is_err()
        );
    }

    /// Invariant: switching the form keeps the wall and the level aside,
    /// so sheet, network and back finds the wall again; and a formula
    /// sets the type to formula, a built-in type drops the formula.
    #[test]
    fn forms_and_formulas_switch_cleanly() {
        let mut p = Porous::starter("tpms").expect("tpms");
        p.apply(&Change {
            form: Some(FormName::Network),
            level: Some(0.3),
            ..Change::default()
        })
        .expect("network");
        p.apply(&Change {
            form: Some(FormName::Sheet),
            ..Change::default()
        })
        .expect("sheet");
        let GeneratorSpec::Tpms(t) = &p.file.zones[0].generator else {
            panic!("tpms")
        };
        assert_eq!((t.wall, t.level), (Some(0.4), None));
        p.apply(&Change {
            formula: Some("sin(X) + sin(Y) + sin(Z)".into()),
            ..Change::default()
        })
        .expect("formula");
        assert!(p.code.contains("sin(X)"), "{}", p.code);
        p.apply(&Change {
            kind: Some(TpmsType::Gyroid),
            ..Change::default()
        })
        .expect("gyroid");
        let GeneratorSpec::Tpms(t) = &p.file.zones[0].generator else {
            panic!("tpms")
        };
        assert_eq!((t.kind, &t.formula), (TpmsType::Gyroid, &None));
    }

    /// Invariant: a honeycomb's alternatives replace each other (cpsi or
    /// pitch, wall or wall_mil), a rectangle gets the second number it
    /// needs, and another family starts from its starter.
    #[test]
    fn honeycomb_alternatives_replace_each_other() {
        let mut p = Porous::starter("tpms").expect("tpms");
        p.apply(&Change {
            family: Some("honeycomb".into()),
            ..Change::default()
        })
        .expect("family");
        assert_eq!((p.family(), p.cells), ("honeycomb", [4, 4, 1]));
        p.apply(&Change {
            pitch: Some(Size2::One(2.0)),
            wall: Some(0.2),
            ..Change::default()
        })
        .expect("pitch");
        p.apply(&Change {
            shape: Some(CellShape::Rectangle),
            ..Change::default()
        })
        .expect("rectangle");
        let GeneratorSpec::Honeycomb(h) = &p.file.zones[0].generator else {
            panic!("honeycomb")
        };
        assert_eq!(h.pitch, Some(Size2::Two([4.0, 2.0])));
        assert_eq!((h.cpsi, h.wall_mil, h.wall), (None, None, Some(0.2)));
        p.apply(&Change {
            shape: Some(CellShape::Hexagon),
            cpsi: Some(600.0),
            ..Change::default()
        })
        .expect("hexagon");
    }

    /// Invariant: the preview's uniform is the crate's with the frame's
    /// origin moved by the surface origin, and its corners are the box
    /// carried into the world; hidden, nothing is drawn.
    #[test]
    fn the_draw_follows_the_shift() {
        let mut p = Porous::starter("tpms").expect("tpms");
        let d = p
            .drawn([1.0, 2.0, 3.0], [1.0; 3], Vec::new())
            .expect("drawn");
        assert_eq!(&d.params[24..27], &[-1.0, -2.0, -3.0]);
        assert_eq!(d.corners[7], [9.0, 8.0, 7.0]);
        assert_eq!((d.lo, d.hi, d.form), ([0.0; 3], [10.0; 3], 0));
        p.shown = false;
        assert!(p.drawn([0.0; 3], [1.0; 3], Vec::new()).is_none());
    }

    /// Invariant: the exact surface is KoflCraft's unit cell of the cells
    /// shown, closed for a sheet, and the file written reads back as the
    /// same structure.
    #[test]
    fn the_exact_surface_and_the_file_come_from_the_crate() {
        let mut p = Porous::starter("tpms").expect("tpms");
        p.apply(&Change {
            cells: Some([1, 1, 1]),
            ..Change::default()
        })
        .expect("cells");
        let cell = p.surface(16).expect("surface");
        assert!(cell.report.closed && cell.report.triangles > 1000);
        let text = p.text().expect("text");
        let again = Porous::from_text(&text, None).expect("again");
        assert_eq!(again.structure, p.structure);
    }
}
