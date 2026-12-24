//! A porous structure shown live in the viewport (plan "Porous structures
//! in a housing", stage 2; PS-36 to PS-39): a TPMS lattice or a honeycomb
//! of KoflCraft's file `koflcraft.porous`, drawn by a ray cast of its
//! solid field on the GPU, and its exact surface on demand. In a housing
//! (stage 4, [`crate::porous_housing`]) it fills the inside, joined to the
//! wall, and the exact surface is housing and structure as one solid.
//! Walls and cells can change across the part (stage 3, grading): the
//! crate finds the lattice for what is shown ([`Porous::lattice`]), and
//! its report says what the grading gives there.
//!
//! The field is KoflCraft's own: the crate `mesh-porous` reads and checks
//! the file, gives the field on the CPU (`Lattice::solid`) and writes the
//! WGSL of the same field for the preview (`mesh_porous::wgsl`), so the
//! picture and the mesh KoflCraft makes come from one definition. Nothing
//! here computes the field itself.
//!
//! The structure is drawn in the numbers of its file (a 5 mm cell spans
//! 5 units), relative to the open mesh's surface origin like everything
//! else the renderer draws, so a housing written in the same units sits
//! around it. When the mesh shown is the housing in other units (metres,
//! say), the structure is drawn in the housing's ([`Porous::view_in`]).

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use mesh_porous;

use mesh_porous::file::{FormName, FrameSpec, GeneratorSpec, Size2, Size3};
use mesh_porous::grade::{CurvesSpec, GradeChange};
use mesh_porous::housing::{self, Across, HouseOptions, Kind, Passage, PortSpec, RampSpec, Role};
use mesh_porous::wgsl::Shown;
use mesh_porous::{
    CellRequest, CellShape, Generator, GradeReport, Issue, Lattice, PorousFile, Structure, TpmsType,
};
use serde::Deserialize;

pub use crate::porous_housing::HousingShown;

/// Numbers in the preview's uniform `Porous`.
pub const PARAMS: usize = mesh_porous::wgsl::PARAMS;
/// Numbers in the uniform `PorousHousing`.
pub const HOUSING_PARAMS: usize = mesh_porous::wgsl::HOUSING_PARAMS;

/// Numbers in the uniform `PorousGrade`.
pub const GRADE_PARAMS: usize = mesh_porous::wgsl::GRADE_PARAMS;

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
    /// The zone's lattice for what is shown (the cells, or the inside of
    /// the housing), its phases found; `None` where `problem` says why.
    pub lattice: Option<Arc<Lattice>>,
    lattice_problem: Option<String>,
    /// What the preview needs of a graded lattice.
    graded: Option<GradeDraw>,
    /// The WGSL of the zone's field and an id of it, so the renderer
    /// builds its pipeline again only when the code changes.
    pub code: Arc<str>,
    pub code_id: u64,
    /// The wall and level a form change left out, so switching back
    /// finds them again.
    kept_wall: Option<f64>,
    kept_level: Option<f64>,
    /// The wall's grading of a sheet and of a network, likewise.
    kept_thickness: [Option<CurvesSpec>; 2],
    /// The housing named in the file, once read.
    pub housing: Option<HousingShown>,
    /// Why the housing named in the file could not be read.
    pub housing_problem: Option<String>,
    /// The structure alone, or the solid it becomes with its housing.
    pub show: Shown,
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
    /// File units in one unit of the viewer: the field, its uniforms and
    /// the box are in file units, everything else as drawn.
    pub view: f32,
    /// The housing round it: `code` then is the joined field's.
    pub housed: Option<HousedDraw>,
    /// The grading, of a zone that has one.
    pub graded: Option<GradeDraw>,
}

/// The grading's part of [`PorousDraw`]: the curves, distances and phases
/// `code` reads.
#[derive(Clone, Debug, PartialEq)]
pub struct GradeDraw {
    /// The uniform `PorousGrade`, `GRADE_PARAMS` numbers.
    pub params: Arc<Vec<f32>>,
    /// The texture `porous_phases`, uploaded again when it is another
    /// one; `None` when the phases need none.
    pub phases: Option<Phases>,
    /// Another number for every grading made, so a frame knows whether
    /// it changed.
    pub id: u64,
}

/// Solved phases as a texture: its nodes and their values, x fastest.
#[derive(Clone, Debug)]
pub struct Phases {
    pub nodes: [u32; 3],
    pub values: Arc<Vec<[f32; 4]>>,
}

impl PartialEq for Phases {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.values, &o.values)
    }
}

impl GradeDraw {
    fn of(lattice: &Lattice) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let params = mesh_porous::wgsl::grade_params(lattice)?;
        let phases = mesh_porous::wgsl::phase_grid(lattice).map(|g| Phases {
            nodes: g.nodes.map(|n| n as u32),
            values: g.values.clone(),
        });
        Some(Self {
            params: Arc::new(params),
            phases,
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        })
    }
}

/// The housing's part of [`PorousDraw`].
#[derive(Clone, Debug)]
pub struct HousedDraw {
    pub params: [f32; HOUSING_PARAMS],
    /// The grid of the housing, uploaded again when its id changes.
    pub nodes: [u32; 3],
    pub texels: Arc<Vec<[u16; 4]>>,
    pub texels_id: u64,
}

impl PartialEq for HousedDraw {
    fn eq(&self, o: &Self) -> bool {
        self.params == o.params && self.texels_id == o.texels_id
    }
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
            lattice: None,
            lattice_problem: None,
            graded: None,
            code: Arc::from(""),
            code_id: 0,
            kept_wall: None,
            kept_level: None,
            kept_thickness: [None, None],
            housing: None,
            housing_problem: None,
            show: Shown::Structure,
        };
        p.read_housing();
        p.cells = p.default_cells();
        p.settle()?;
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

    /// The same as written to `path`.
    pub fn text_at(&self, path: &Path) -> Result<String, Issue> {
        mesh_porous::write(&self.file_at(path))
    }

    /// Read the housing the file names, beside the file. Without it the
    /// cells are shown alone, and `housing_problem` says why.
    fn read_housing(&mut self) {
        self.housing = None;
        self.housing_problem = None;
        let Some(h) = &self.structure.housing else {
            return;
        };
        let beside = self.path.as_ref().and_then(|p| p.parent());
        let path = beside.map_or(PathBuf::from(&h.file), |d| d.join(&h.file));
        match HousingShown::open(path, &self.structure) {
            Ok(h) => self.housing = Some(h),
            Err(e) => self.housing_problem = Some(e),
        }
    }

    /// Why the structure is not shown in the housing its file names.
    pub fn problem(&self) -> Option<&str> {
        let of_housing = self.housing.as_ref().and_then(|h| h.problem.as_deref());
        self.housing_problem
            .as_deref()
            .or(of_housing)
            .or(self.lattice_problem.as_deref())
    }

    /// What the zone's grading gives where it is shown, with places;
    /// `None` without one.
    pub fn graded(&self) -> Option<&GradeReport> {
        self.lattice.as_ref()?.report.as_ref()
    }

    /// From where to where x, y, z and the distance r from the z axis run
    /// in what is shown, in the lattice frame.
    pub fn extent(&self) -> Option<[[f64; 2]; 4]> {
        let r = &self.lattice.as_ref()?.region;
        let far = |k: usize| r.lo[k].abs().max(r.hi[k].abs());
        let [x, y, z] = [0, 1, 2].map(|k| [r.lo[k], r.hi[k]]);
        Some([x, y, z, [0.0, far(0).hypot(far(1))]])
    }

    /// The housing's name in a structure file at `file` (absolute while
    /// the structure was never saved).
    fn housing_name(housing: &Path, file: Option<&Path>) -> String {
        let full = |p: &Path| std::path::absolute(p).unwrap_or(p.to_path_buf());
        match file {
            Some(f) => housing::seen_from(&full(f), &full(housing)),
            None => full(housing).to_string_lossy().into_owned(),
        }
    }

    /// Put the structure into the housing at `path`: what the surface is,
    /// its ports and the join are found unless `options` say.
    pub fn house(&mut self, path: &Path, options: &HouseOptions) -> Result<(), Refused> {
        let name = Self::housing_name(path, self.path.as_deref());
        let (file, shown) =
            HousingShown::place(&self.file, path, &name, options).map_err(Refused)?;
        let mut next = self.clone();
        next.structure = mesh_porous::check(&file).map_err(Refused)?;
        next.file = file;
        next.housing = Some(shown);
        next.housing_problem = None;
        next.changed = true;
        next.settle()?;
        *self = next;
        Ok(())
    }

    /// Take the structure out of its housing: the plain cells again.
    pub fn unhouse(&mut self) -> Result<(), Refused> {
        let mut file = self.file.clone();
        let Some(h) = file.housing.take() else {
            return Ok(());
        };
        for (z, checked) in file.zones.iter_mut().zip(&self.structure.zones) {
            z.join = None;
            z.fill = None;
            z.keep_out.clear();
            let round = round_of(z);
            if z.frame == housing::frame_for(&checked.generator, &h.ports, round) {
                z.frame = round.map(|r| FrameSpec {
                    cylindrical: Some(r),
                    ..FrameSpec::default()
                });
            }
        }
        file.format_version = file.version().to_string();
        let mut next = self.clone();
        next.structure = mesh_porous::check(&file).map_err(Refused)?;
        next.file = file;
        next.housing = None;
        next.housing_problem = None;
        next.show = Shown::Structure;
        next.changed = true;
        next.settle()?;
        *self = next;
        Ok(())
    }

    /// The structure was written to `path`: from now on its housing is
    /// named as seen from there.
    pub fn saved(&mut self, path: PathBuf) -> Result<(), Refused> {
        self.file = self.file_at(&path);
        self.structure = mesh_porous::check(&self.file).map_err(Refused)?;
        if let Some(h) = &mut self.housing {
            h.follow(&self.structure)
                .map_err(|e| refused("housing", e))?;
        }
        self.path = Some(path);
        self.changed = false;
        Ok(())
    }

    /// The file as it is written to `path`.
    pub fn file_at(&self, path: &Path) -> PorousFile {
        let mut file = self.file.clone();
        if let (Some(spec), Some(h)) = (&mut file.housing, &self.housing) {
            spec.file = Self::housing_name(&h.path, Some(path));
        }
        file
    }

    /// The zone in its housing, for the crate's joined field.
    pub fn housed(&self) -> Option<mesh_porous::Housed<'_>> {
        let shell = self.housing.as_ref()?.shell.as_deref()?;
        mesh_porous::Housed::new(&self.structure, self.lattice.as_deref()?, shell)
    }

    /// Find the lattice for what is shown, and what the preview draws of
    /// it. A grading that cannot be drawn is refused, unless it only
    /// waits for a housing that could not be read.
    fn settle(&mut self) -> Result<(), Refused> {
        let shell = self.housing.as_ref().and_then(|h| h.shell.as_deref());
        let before = self.lattice.as_deref();
        let made = self.zone().map(|zone| match shell {
            Some(shell) => Lattice::in_housing_after(before, zone, shell),
            None => {
                let r = self.request(4);
                Lattice::piece_after(before, zone, r.cells, r.length)
            }
        });
        (self.lattice, self.lattice_problem) = match made {
            Some(Ok(l)) => (Some(Arc::new(l)), None),
            Some(Err(e)) if self.structure.housing.is_some() && shell.is_none() => {
                (None, Some(e.message))
            }
            Some(Err(e)) => return Err(Refused(vec![e])),
            None => (None, None),
        };
        self.graded = self.lattice.as_deref().and_then(GradeDraw::of);
        let code = match (self.housed(), self.lattice.as_deref()) {
            (Some(h), _) => mesh_porous::wgsl::housed_shader(h.lattice),
            (None, Some(l)) => mesh_porous::wgsl::shader(l),
            _ => String::new(),
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        code.hash(&mut h);
        self.code_id = h.finish();
        self.code = Arc::from(code);
        Ok(())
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

    /// The lattice box shown: the cells, or what holds the housing.
    pub fn bounds_local(&self) -> Option<([f64; 3], [f64; 3])> {
        if let Some(h) = self.housed() {
            let (lo, hi) = h.shell.body.bounds();
            // Clear of the housing, so the box never cuts it.
            let pad = h.shell.housing.wall + 0.5 * h.shell.baked.step;
            let mut b = murmel_mesh::Bounds::empty();
            for i in 0..8 {
                b.add(h.zone.frame.to_local([0, 1, 2].map(|k| {
                    if i >> k & 1 == 1 {
                        hi[k] + pad
                    } else {
                        lo[k] - pad
                    }
                })));
            }
            return Some((b.min, b.max));
        }
        let r = &self.lattice.as_ref()?.region;
        Some((r.lo, r.hi))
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

    /// File units in one unit of the viewer while the mesh of `mesh`
    /// shows: other than 1 where that is the housing, in its own units.
    pub fn view_in(&self, mesh: Option<&Path>) -> f64 {
        self.housing
            .as_ref()
            .filter(|h| mesh.is_some_and(|m| same_file(m, &h.path)))
            .map_or(1.0, HousingShown::scale)
    }

    /// The box around the structure, `view` file units being one unit of
    /// the viewer.
    pub fn bounds(&self, view: f64) -> Option<murmel_mesh::Bounds> {
        let mut b = murmel_mesh::Bounds::empty();
        for c in self.corners()? {
            b.add(c.map(|x| x / view));
        }
        Some(b)
    }

    /// Apply `change` to the zone shown. The file is checked as KoflCraft
    /// checks it; a change it refuses leaves the structure as it was.
    pub fn apply(&mut self, change: &Change) -> Result<(), Refused> {
        let mut next = self.clone();
        next.take(change)?;
        *self = next;
        Ok(())
    }

    fn take(&mut self, change: &Change) -> Result<(), Refused> {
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
        let form = file.zones.get(self.zone).and_then(form_of);
        if change.takes_housing_again() {
            file = self.taken_again(&file, change)?;
        }
        change.apply_housing(&mut file)?;
        // The usual join and place follow the structure, those set by
        // hand stay.
        let usual = self.structure.zones.get(self.zone).map(|z| {
            let ports = self.file.housing.as_ref().map_or(&[][..], |h| &h.ports);
            (
                housing::default_join(&z.generator),
                housing::frame_for(
                    &z.generator,
                    ports,
                    self.file.zones.get(self.zone).and_then(round_of),
                ),
            )
        });
        let placed_usual = file
            .zones
            .get(self.zone)
            .zip(usual.as_ref())
            .is_some_and(|(z, (_, frame))| z.frame == *frame);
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
                    // What was graded was the other family's.
                    zone.grade = None;
                    if let Some(f) = &mut zone.frame {
                        f.cylindrical = None;
                    }
                    zone.frame = zone.frame.take().filter(|f| *f != FrameSpec::default());
                    switched = true;
                }
            }
            match &mut zone.generator {
                GeneratorSpec::Tpms(t) => {
                    apply_tpms(t, change, &mut kept_wall, &mut kept_level);
                }
                GeneratorSpec::Honeycomb(h) => apply_honeycomb(h, change),
            }
            // The wall's grading belongs to the form it was made for.
            let now = form_of(zone);
            if !switched && now != form {
                let curves = zone.grade.as_mut().and_then(|g| g.thickness.take());
                let slot = |f| match f {
                    Some(FormName::Sheet) => Some(0),
                    Some(FormName::Network) => Some(1),
                    _ => None,
                };
                if let (Some(i), Some(c)) = (slot(form), curves) {
                    self.kept_thickness[i] = Some(c);
                }
                if let Some(c) = slot(now).and_then(|i| self.kept_thickness[i].clone()) {
                    zone.grade.get_or_insert_default().thickness = Some(c);
                }
                zone.grade = zone.grade.take().filter(|g| *g != Default::default());
            }
            switched
        };
        if let Some(g) = &change.grade {
            file.regrade(self.zone, g);
        }
        file.format_version = file.version().to_string();
        if let (Some(h), Some((join, _))) = (&file.housing, usual) {
            let mut bare = file.clone();
            bare.zones.iter_mut().for_each(|z| z.join = None);
            let generator = mesh_porous::check(&bare)
                .map_err(Refused)?
                .zones
                .into_iter()
                .nth(self.zone)
                .map(|z| z.generator);
            let ports = h.ports.clone();
            if let (Some(z), Some(g)) = (file.zones.get_mut(self.zone), generator) {
                if z.join.as_ref() == Some(&join) || change.usual_join || family_changed {
                    z.join = Some(housing::default_join(&g));
                }
                if placed_usual {
                    z.frame = housing::frame_for(&g, &ports, round_of(z));
                }
                change.apply_place(z);
            }
        }
        let structure = mesh_porous::check(&file).map_err(Refused)?;
        let edited = file != self.file;
        if edited
            && structure.housing != self.structure.housing
            && let Some(h) = &mut self.housing
        {
            h.follow(&structure).map_err(|e| refused("housing", e))?;
        }
        if let Some(show) = change.show {
            self.show = show.into();
        }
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
        self.changed |= edited;
        if edited || change.cells.is_some() {
            self.settle()?;
        }
        Ok(())
    }

    /// The file with its housing taken otherwise: another kind or unit,
    /// so its ports are found again.
    fn taken_again(&self, file: &PorousFile, change: &Change) -> Result<PorousFile, Refused> {
        let (Some(h), Some(spec)) = (&self.housing, &file.housing) else {
            return Err(refused("housing", "the structure is in no housing"));
        };
        let kind = change.housing_kind.unwrap_or(spec.kind);
        let options = HouseOptions {
            units: change.housing_units.clone().or(spec.units.clone()),
            kind: Some(kind),
            wall: spec.wall.filter(|_| kind == Kind::Flow),
        };
        h.place_again(file, &spec.file, &options).map_err(Refused)
    }

    /// What the renderer draws, `shift` being the surface origin of the
    /// open mesh; `None` while hidden.
    pub fn drawn(
        &self,
        shift: [f64; 3],
        view: f64,
        color: [f32; 3],
        clips: Vec<[f32; 4]>,
    ) -> Option<PorousDraw> {
        if !self.shown {
            return None;
        }
        let lattice = self.lattice.as_deref()?;
        let zone = &lattice.zone;
        let (lo, hi) = self.bounds_local()?;
        let corners = self.corners()?;
        let mut params = mesh_porous::wgsl::params(lattice);
        // The frame's origin as drawn, in file units: the uniform's
        // origin row.
        let moved = shift.map(|x| x * view);
        for k in 0..3 {
            params[24 + k] = (zone.frame.origin[k] - moved[k]) as f32;
        }
        let housed = self
            .housed()
            .zip(self.housing.as_ref())
            .map(|(h, shown)| HousedDraw {
                params: mesh_porous::wgsl::housing_params(&h, self.show, moved),
                nodes: h.shell.baked.nodes.map(|n| n as u32),
                texels: shown.texels.clone(),
                texels_id: shown.texels_id,
            });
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
            corners: corners.map(|c| [0, 1, 2].map(|k| (c[k] / view - shift[k]) as f32)),
            color,
            form,
            clips,
            material: crate::look::Material::default(),
            view: view as f32,
            housed,
            graded: self.graded.clone(),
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

    /// Housing and structure as one closed solid, in the file's
    /// coordinates: KoflCraft's `porous.body`. `resolution` left out
    /// takes as many grid cubes as the walls need.
    pub fn body(&self, resolution: Option<usize>) -> Result<mesh_porous::FusedBody, String> {
        let zone = self.zone().ok_or("the structure has no zone")?;
        let shown = self
            .housing
            .as_ref()
            .ok_or("the structure is in no housing")?;
        let coarse = shown.shell.as_ref().ok_or_else(|| {
            shown
                .problem
                .clone()
                .unwrap_or("the housing has no inside".into())
        })?;
        let body = mesh_porous::Body::clone(&shown.body);
        let shell = mesh_porous::Shell::new(coarse.housing.clone(), body, None)
            .map_err(|e| e.to_string())?;
        let lattice = Lattice::in_housing(zone, &shell).map_err(|e| e.to_string())?;
        let housed = mesh_porous::Housed::new(&self.structure, &lattice, &shell)
            .ok_or("the housing read is not the file's")?;
        let request = mesh_porous::BodyRequest { resolution };
        mesh_porous::fused_body(&housed, self.structure.units, &request).map_err(|e| e.to_string())
    }
}

/// Whether two paths name one file, as far as the disk says.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn refused(place: &str, message: impl Into<String>) -> Refused {
    Refused(vec![Issue {
        place: place.into(),
        message: message.into(),
    }])
}

fn family_of(g: &GeneratorSpec) -> &'static str {
    match g {
        GeneratorSpec::Tpms(_) => "tpms",
        GeneratorSpec::Honeycomb(_) => "honeycomb",
    }
}

/// The form of a zone's TPMS.
fn form_of(z: &mesh_porous::file::ZoneSpec) -> Option<FormName> {
    match &z.generator {
        GeneratorSpec::Tpms(t) => Some(t.form),
        GeneratorSpec::Honeycomb(_) => None,
    }
}

/// The cells round an axis of a zone's frame.
fn round_of(z: &mesh_porous::file::ZoneSpec) -> Option<mesh_porous::CylindricalSpec> {
    z.frame.as_ref().and_then(|f| f.cylindrical)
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
    /// In a housing: the structure alone or the fused solid.
    #[serde(default)]
    pub show: Option<ShowName>,
    /// Whether the housing's surface is its metal or the space inside;
    /// its ports are found again.
    #[serde(default)]
    pub housing_kind: Option<Kind>,
    /// The unit of the housing's STL; its ports are found again.
    #[serde(default)]
    pub housing_units: Option<String>,
    /// The wall put round a flow space, 0 for none.
    #[serde(default)]
    pub housing_wall: Option<f64>,
    /// All ports of the housing in place of those it has.
    #[serde(default)]
    pub ports: Option<Vec<PortSpec>>,
    /// A change of one port, by its name.
    #[serde(default)]
    pub port: Option<PortChange>,
    /// The join, each value 0 for none.
    #[serde(default)]
    pub join: Option<JoinChange>,
    /// Go back to the usual join of the structure.
    #[serde(default)]
    pub usual_join: bool,
    /// In a housing: where the structure's cells start.
    #[serde(default)]
    pub origin: Option<[f64; 3]>,
    /// In a housing: the way the structure's z axis (a honeycomb's
    /// channels) runs.
    #[serde(default)]
    pub along: Option<[f64; 3]>,
    /// How walls and cells change across the part, cells round an axis
    /// and a blend of two types (the tool `porous.grade`).
    #[serde(skip)]
    pub grade: Option<GradeChange>,
}

/// [`Shown`] as the tools name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowName {
    Structure,
    Solid,
}

impl From<ShowName> for Shown {
    fn from(s: ShowName) -> Self {
        match s {
            ShowName::Structure => Shown::Structure,
            ShowName::Solid => Shown::Fused,
        }
    }
}

/// A change of one port: what is left out stays.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortChange {
    pub name: String,
    #[serde(default)]
    pub rename: Option<String>,
    #[serde(default)]
    pub role: Option<Role>,
    /// Another passage than both gets a seal unless one is given.
    #[serde(default)]
    pub passage: Option<Passage>,
    #[serde(default)]
    pub clear: Option<f64>,
    #[serde(default)]
    pub across: Option<Across>,
    #[serde(default)]
    pub seal: Option<f64>,
}

/// A change of the join: what is left out stays, 0 takes it away.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinChange {
    #[serde(default)]
    pub fillet: Option<f64>,
    /// The ramp's band.
    #[serde(default)]
    pub ramp: Option<f64>,
    /// The wall at the housing (sheets and honeycombs).
    #[serde(default)]
    pub ramp_to: Option<f64>,
    /// By how much a network's struts grow there.
    #[serde(default)]
    pub ramp_add: Option<f64>,
    #[serde(default)]
    pub skin: Option<f64>,
    #[serde(default)]
    pub fill_below: Option<f64>,
}

/// The seal a port gets when it is given to one passage: twice the wall
/// of a sheet, three pitches of a honeycomb (the length of its plugs).
fn usual_seal(g: &GeneratorSpec, units_mm: f64) -> f64 {
    let x = match g {
        GeneratorSpec::Tpms(t) => 2.0 * t.wall.unwrap_or(0.1 * t.cell.get()[0]),
        GeneratorSpec::Honeycomb(h) => {
            let pitch = match h.pitch {
                Some(Size2::One(p)) => p,
                Some(Size2::Two(p)) => p[0].max(p[1]),
                None => (645.16 / h.cpsi.unwrap_or(400.0)).sqrt() / units_mm,
            };
            3.0 * pitch
        }
    };
    let digits = 10f64.powf(2.0 - x.log10().floor());
    (x * digits).round() / digits
}

impl Change {
    fn takes_housing_again(&self) -> bool {
        self.housing_kind.is_some() || self.housing_units.is_some()
    }

    fn apply_housing(&self, file: &mut PorousFile) -> Result<(), Refused> {
        let asks = self.housing_wall.is_some()
            || self.ports.is_some()
            || self.port.is_some()
            || self.join.is_some()
            || self.usual_join
            || self.origin.is_some()
            || self.along.is_some();
        let units = if file.units == "m" { 1000.0 } else { 1.0 };
        let generator = file.zones.first().map(|z| z.generator.clone());
        let Some(h) = &mut file.housing else {
            return if asks {
                Err(refused(
                    "housing",
                    "the structure is in no housing; porous.house puts it into one",
                ))
            } else {
                Ok(())
            };
        };
        if let Some(w) = self.housing_wall {
            h.wall = Some(w).filter(|w| *w != 0.0);
        }
        if let Some(p) = &self.ports {
            h.ports = p.clone();
        }
        let Some(c) = &self.port else {
            return Ok(());
        };
        let names: Vec<&str> = h.ports.iter().map(|q| q.name.as_str()).collect();
        let missing = format!("no port \"{}\"; there are {}", c.name, names.join(", "));
        let Some(q) = h.ports.iter_mut().find(|q| q.name == c.name) else {
            return Err(refused("port", missing));
        };
        if let Some(n) = &c.rename {
            q.name = n.clone();
        }
        if c.role.is_some() {
            q.role = c.role;
        }
        if let Some(x) = c.clear {
            q.clear = Some(x).filter(|x| *x != 0.0);
        }
        if let Some(a) = c.across {
            q.across = a;
        }
        if c.seal.is_some() {
            q.seal = c.seal;
        }
        if let Some(p) = c.passage {
            q.passage = p;
        }
        if q.passage == Passage::Both {
            q.seal = None;
        } else if q.seal.is_none() {
            q.seal = generator.map(|g| usual_seal(&g, units));
        }
        Ok(())
    }

    /// The zone's join and place.
    fn apply_place(&self, z: &mut mesh_porous::file::ZoneSpec) {
        let some = |x: f64| Some(x).filter(|x| *x != 0.0);
        if let Some(c) = &self.join {
            let mut j = z.join.clone().unwrap_or_default();
            if let Some(x) = c.fillet {
                j.fillet = some(x);
            }
            if let Some(x) = c.skin {
                j.skin = some(x);
            }
            if let Some(x) = c.fill_below {
                j.fill_below = some(x);
            }
            if let Some(x) = c.ramp {
                let (to, add) = j.ramp.take().map_or((None, None), |r| (r.to, r.add));
                j.ramp = some(x).map(|band| RampSpec { band, to, add });
            }
            if let Some(r) = &mut j.ramp {
                r.to = c.ramp_to.or(r.to);
                r.add = c.ramp_add.or(r.add);
            }
            z.join = Some(j);
        }
        if self.origin.is_some() || self.along.is_some() {
            let f = z.frame.get_or_insert_with(FrameSpec::default);
            if self.origin.is_some() {
                f.origin = self.origin;
            }
            if self.along.is_some() {
                f.align_z = self.along;
                f.rotate = None;
            }
        }
    }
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

    /// Invariant: a grading is one change like the others: refused, it
    /// leaves the structure, what it draws and its report as they were;
    /// taken, it draws with another number and tells what came of it;
    /// a network and back finds the walls' curves again, and another
    /// family starts without any. The tool's test sees one structure; it
    /// does not switch form or family, nor look at what is drawn.
    #[test]
    fn a_grading_is_a_change_like_the_others() {
        let grade = |v: serde_json::Value| Change {
            grade: Some(serde_json::from_value(v).expect("a change")),
            ..Change::default()
        };
        let mut p = Porous::starter("tpms").expect("tpms");
        assert!(p.graded.is_none() && p.graded().is_none());
        let line = |to: f64| {
            serde_json::json!({"thickness": {"x":
                {"kind": "linear", "over": [0, 10], "from": 1, "to": to}}})
        };
        p.apply(&grade(line(2.0))).expect("thicker along x");
        let drawn = p.graded.clone().expect("drawn");
        let wall = p.graded().and_then(|g| g.thickness).expect("report");
        assert!(wall.max.value > 0.7 && wall.min.value < 0.5, "{wall:?}");
        let before = p.file.clone();
        let refused = serde_json::json!({"cell": {"x": {"kind": "constant", "value": 0.0}}});
        p.apply(&grade(refused)).expect_err("cells of size 0");
        assert_eq!((&p.file, p.graded.as_ref()), (&before, Some(&drawn)));
        p.apply(&grade(line(3.0))).expect("thicker still");
        assert_ne!(p.graded.as_ref().map(|g| g.id), Some(drawn.id));

        let form = |form| Change {
            form: Some(form),
            ..Change::default()
        };
        p.apply(&form(FormName::Network)).expect("network");
        assert!(p.file.zones[0].grade.is_none(), "factors on no wall");
        p.apply(&form(FormName::Sheet)).expect("sheet");
        assert!(p.graded().and_then(|g| g.thickness).is_some());
        p.apply(&Change {
            family: Some("honeycomb".into()),
            ..Change::default()
        })
        .expect("honeycomb");
        assert!(p.graded.is_none() && p.file.zones[0].grade.is_none());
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
            .drawn([1.0, 2.0, 3.0], 1.0, [1.0; 3], Vec::new())
            .expect("drawn");
        assert_eq!(&d.params[24..27], &[-1.0, -2.0, -3.0]);
        assert_eq!(d.corners[7], [9.0, 8.0, 7.0]);
        assert_eq!((d.lo, d.hi, d.form), ([0.0; 3], [10.0; 3], 0));
        p.shown = false;
        assert!(p.drawn([0.0; 3], 1.0, [1.0; 3], Vec::new()).is_none());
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
