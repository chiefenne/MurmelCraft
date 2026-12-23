//! The housing of the porous structure shown (plan "Porous structures in
//! a housing", stage 4; PS-28 to PS-34): its surface, read from an STL or
//! STEP file, and what KoflCraft's crate `mesh-porous` makes of it: the
//! openings, the inside and the grid the GPU preview draws from. What of
//! it depends on a change is made again, the rest is kept.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mesh_porous::housing::HouseOptions;
use mesh_porous::{Body, Issue, Kind, Opening, PorousFile, Shell, Structure};

/// Nodes of the preview's grid, about: made in well under a second, and
/// finer than the eye sees between the housing and the structure.
const PREVIEW_NODES: f64 = 4.0e5;

type Triangles = Vec<[[f64; 3]; 3]>;

/// The housing read, beside the structure's file.
#[derive(Clone, Debug)]
pub struct HousingShown {
    /// The file read.
    pub path: PathBuf,
    /// Its triangles in its own numbers (a STEP file's in metres).
    triangles: Arc<Triangles>,
    /// The surface in the structure file's units, and the factor there.
    pub body: Arc<Body>,
    scale: f64,
    /// Every opening found for the kind the housing has, and that kind.
    pub openings: Arc<Vec<Opening>>,
    kind: Kind,
    /// Its inside; `None` while `problem` says why there is none.
    pub shell: Option<Arc<Shell>>,
    pub problem: Option<String>,
    /// The shell's grid as the preview's texture, and an id of it.
    pub texels: Arc<Vec<[u16; 4]>>,
    pub texels_id: u64,
}

/// The triangles of the housing at `path`, and what of a STEP file could
/// not be read.
fn read(path: &Path) -> Result<(Triangles, Option<String>), String> {
    let stl = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"));
    if !stl && !crate::geometry::is_step(path) {
        return Err(format!(
            "{}: a housing is an STL or a STEP file",
            path.display()
        ));
    }
    crate::geometry::read_shape(path)
        .map(|s| (s.triangles, s.missing))
        .map_err(|e| format!("{}: {}", path.display(), e.message))
}

fn openings(body: &Body, kind: Kind) -> Vec<Opening> {
    match kind {
        Kind::Solid => body.openings_of_solid(),
        Kind::Flow => body.openings_of_flow(),
    }
}

impl HousingShown {
    /// The housing the checked `structure` names, read from `path`.
    pub fn open(path: PathBuf, structure: &Structure) -> Result<Self, String> {
        let (triangles, missing) = read(&path)?;
        Self::of(path, triangles, missing, structure)
    }

    fn of(
        path: PathBuf,
        triangles: Triangles,
        missing: Option<String>,
        structure: &Structure,
    ) -> Result<Self, String> {
        let h = structure
            .housing
            .as_ref()
            .ok_or("the file has no housing")?;
        let scale = h.scale(structure.units);
        let body = Body::new(&triangles, scale)?;
        // A face left out leaves a hole no port closes.
        if let Some(m) = missing.filter(|_| body.open_edges() > 0) {
            return Err(format!("the housing has holes: {m}"));
        }
        let mut shown = Self {
            path,
            triangles: Arc::new(triangles),
            openings: Arc::new(openings(&body, h.kind)),
            kind: h.kind,
            body: Arc::new(body),
            scale,
            shell: None,
            problem: None,
            texels: Arc::default(),
            texels_id: 0,
        };
        shown.shell_for(structure);
        Ok(shown)
    }

    /// Put the structure of `file` into the housing at `path`
    /// ([`mesh_porous::house`]): the changed file, and the housing read.
    pub fn place(
        file: &PorousFile,
        path: &Path,
        name: &str,
        options: &HouseOptions,
    ) -> Result<(PorousFile, Self), Vec<Issue>> {
        let bad = |message: String| {
            vec![Issue {
                place: "housing.file".into(),
                message,
            }]
        };
        let (triangles, missing) = read(path).map_err(bad)?;
        let placed = mesh_porous::house(file, name, &triangles, options)?;
        let structure = mesh_porous::check(&placed.file)?;
        let shown = Self::of(path.to_path_buf(), triangles, missing, &structure).map_err(bad)?;
        Ok((placed.file, shown))
    }

    /// The same housing taken otherwise (another kind or unit), its ports
    /// found again.
    pub fn place_again(
        &self,
        file: &PorousFile,
        name: &str,
        options: &HouseOptions,
    ) -> Result<PorousFile, Vec<Issue>> {
        mesh_porous::house(file, name, &self.triangles, options).map(|p| p.file)
    }

    /// Follow a changed structure, making again only what it changes.
    pub fn follow(&mut self, structure: &Structure) -> Result<(), String> {
        let h = structure
            .housing
            .as_ref()
            .ok_or("the file has no housing")?;
        let scale = h.scale(structure.units);
        if scale != self.scale {
            self.body = Arc::new(Body::new(&self.triangles, scale)?);
            self.scale = scale;
            self.shell = None;
        }
        if h.kind != self.kind || self.shell.is_none() {
            self.openings = Arc::new(openings(&self.body, h.kind));
            self.kind = h.kind;
        }
        self.shell_for(structure);
        Ok(())
    }

    fn shell_for(&mut self, structure: &Structure) {
        let Some(h) = &structure.housing else {
            return;
        };
        if let Some(shell) = &mut self.shell
            && (shell.housing == *h || Arc::make_mut(shell).rehouse(h.clone()))
        {
            return;
        }
        match Shell::new(h.clone(), Body::clone(&self.body), Some(PREVIEW_NODES)) {
            Ok(shell) => {
                static NEXT: AtomicU64 = AtomicU64::new(1);
                self.texels = Arc::new(mesh_porous::wgsl::grid_texels(&shell.baked));
                self.texels_id = NEXT.fetch_add(1, Ordering::Relaxed);
                self.shell = Some(Arc::new(shell));
                self.problem = None;
            }
            Err(e) => {
                self.shell = None;
                self.problem = Some(e.to_string());
            }
        }
    }

    /// The housing's own numbers to the structure file's units.
    pub fn scale(&self) -> f64 {
        self.scale
    }
}
