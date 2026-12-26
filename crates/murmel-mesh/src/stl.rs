//! Reader for STL surfaces (`.stl`), ASCII and binary, written from the
//! format's description (3D Systems, "StereoLithography Interface
//! Specification", 1989; the binary layout of an 80-byte header, a
//! 32-bit little-endian facet count and 50 bytes per facet).
//!
//! An STL opens as a surface model: a [`Mesh`] without cells whose
//! boundary is the facets, **in file order** (facet `i` of the file is
//! boundary polygon `i`; none is dropped or moved, degenerate ones too),
//! so a patch per facet (`boundary_patch`) is KoflCraft's `facet_patch`.
//! The rules follow KoflCraft's STL import, so both number points,
//! facets and patches alike:
//!
//! - A file is binary when its size is exactly 84 + 50 bytes per facet
//!   of the count it declares (a binary header may start with `solid`
//!   too); otherwise it is read as ASCII.
//! - Corners with the same coordinates are one point (their `f64` bits
//!   compared, with `-0` taken as `0`); the facet normal in the file is
//!   not used, the order of the corners gives the facet's side.
//! - Every ASCII `solid <name>` becomes a patch (solids of the same name
//!   one patch); a binary file, or a solid without a name, is the patch
//!   `surface`. Names are made hand-off names (ASCII letters, digits,
//!   `_` and `-`, others `_`, made unique with `_2`, `_3`, …) and keep
//!   the solid's name as `source_name` when it differs; the role is
//!   guessed from the solid's name ([`PatchRole::guess`]).
//!
//! What is wrong with the surface is reported, never refused: open
//! edges, edges of more than two facets, facets wound both ways, no
//! positive volume, several pieces and degenerate facets each give a
//! warning in [`Mesh::warnings`] ([`check_surface`]).
//!
//! The metadata records `stl_format` (`ascii`, `binary`), `stl_name`
//! (the file name) and `stl_sha256`, the SHA-256 of the file's bytes,
//! which KoflCraft's patch map (`koflcraft.patch-map` 1.0) names the STL
//! by.

use std::collections::HashMap;
use std::path::Path;

use crate::fasthash::FastMap;
use crate::{FileHash, Mesh, MeshError, Patch, PatchRole, Polygons, boundary};

/// The patch of a binary file and of a solid without a name.
pub const SURFACE: &str = "surface";

/// The longest patch name FoehnCraft and KoflCraft take.
pub const MAX_NAME_LEN: usize = 64;

fn broken(line: Option<usize>, reason: impl std::fmt::Display) -> MeshError {
    match line {
        Some(l) => MeshError::new("MESH021", format!("line {l}: {reason}")),
        None => MeshError::new("MESH021", reason.to_string()),
    }
}

/// Whether `path` names an STL file, by its extension.
pub fn is_stl(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
}

/// Read the STL file at `path` as a surface model.
pub fn read_stl(path: &Path) -> Result<Mesh, MeshError> {
    read_stl_with(path, true)
}

/// As [`read_stl`]; without `hash` no BLAKE3 hash of the file is taken
/// ([`Mesh::file_blake3`] stays empty). The SHA-256 the patch map needs
/// is always taken.
pub fn read_stl_with(path: &Path, hash: bool) -> Result<Mesh, MeshError> {
    let bytes = std::fs::read(path).map_err(|e| {
        MeshError::new("MESH001", format!("{} cannot be read: {e}", path.display()))
    })?;
    let mut mesh = read_stl_bytes(&bytes)?;
    if let Some(name) = path.file_name() {
        mesh.metadata
            .insert("stl_name".into(), name.to_string_lossy().into_owned());
    }
    mesh.files = vec![path.to_path_buf()];
    if hash {
        mesh.file_blake3 = vec![FileHash::Blake3.of_bytes(&bytes)];
    }
    Ok(mesh)
}

/// Read an STL file's bytes as a surface model.
pub fn read_stl_bytes(bytes: &[u8]) -> Result<Mesh, MeshError> {
    let mut s = Indexed::default();
    let binary = binary_count(bytes).is_some();
    if let Some(n) = binary_count(bytes) {
        for k in 0..n {
            let r = &bytes[84 + 50 * k..84 + 50 * (k + 1)];
            let corner = |v: usize| {
                [0, 1, 2].map(|a| {
                    let o = 12 + 12 * v + 4 * a;
                    let mut b = [0u8; 4];
                    b.copy_from_slice(&r[o..o + 4]);
                    f64::from(f32::from_le_bytes(b))
                })
            };
            s.add([corner(0), corner(1), corner(2)], SURFACE);
        }
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| {
            let declared = bytes
                .get(80..84)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            match declared {
                Some(n) => broken(
                    None,
                    format!(
                        "not ASCII text, and not a binary STL either: its header declares {n} facets, {} bytes, but the file has {}",
                        84 + 50 * u64::from(n),
                        bytes.len()
                    ),
                ),
                None => broken(None, "not ASCII text and too short for a binary STL"),
            }
        })?;
        parse_ascii(text.trim_start_matches('\u{feff}'), &mut s)?;
    }
    if s.patch_of.is_empty() {
        return Err(MeshError::new("MESH010", "the STL file has no facets"));
    }
    let mut mesh = Mesh {
        patches: patches_from_names(&s.names),
        points: s.points,
        boundary: s.facets,
        boundary_patch: s.patch_of,
        cell_faces: vec![0],
        ..Mesh::default()
    };
    mesh.metadata.insert(
        "stl_format".into(),
        if binary { "binary" } else { "ascii" }.into(),
    );
    mesh.metadata
        .insert("stl_sha256".into(), FileHash::Sha256.of_bytes(bytes));
    boundary::link(&mut mesh, Polygons::new(), None);
    mesh.warnings = check_surface(&mesh);
    Ok(mesh)
}

/// `old`, a surface model of triangles, healed: the `points` and
/// `triangles` that KoflCraft's heal module made of it, facet `f` in patch
/// `facet_patch[f]` of `patches`, with `heal_log`, the list of the repairs
/// (JSON). It is no longer the file it was read from, so the digest of
/// that file and the resolution of a STEP file go, and with them the
/// patch maps that number its triangles; the feature lines go too.
pub fn healed(
    old: &Mesh,
    points: Vec<[f64; 3]>,
    triangles: &[[u32; 3]],
    patches: Vec<Patch>,
    facet_patch: Vec<u32>,
    heal_log: String,
) -> Mesh {
    let mut boundary = Polygons::new();
    for t in triangles {
        boundary.push(*t);
    }
    let mut metadata = old.metadata.clone();
    for key in ["stl_sha256", "step_sha256", "step_resolution"] {
        metadata.remove(key);
    }
    metadata.insert(crate::surface_file::HEAL_LOG_KEY.into(), heal_log);
    // the digest of a STEP file no longer says that it is in metres
    let unit = crate::units::unit_of(old).name();
    metadata.insert(crate::units::UNIT_KEY.into(), unit.into());
    let mut mesh = Mesh {
        points,
        boundary,
        boundary_patch: facet_patch,
        patches,
        cell_faces: vec![0],
        files: old.files.clone(),
        file_blake3: old.file_blake3.clone(),
        metadata,
        ..Mesh::default()
    };
    boundary::link(&mut mesh, Polygons::new(), None);
    mesh.warnings = check_surface(&mesh);
    mesh
}

/// The facet count of a binary STL: when the file is exactly as long as
/// the count in its header says (84 + 50 bytes per facet). Checked
/// before anything is allocated from the count (KoflCraft SW-17).
fn binary_count(bytes: &[u8]) -> Option<usize> {
    let c = bytes.get(80..84)?;
    let n = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize;
    (n.checked_mul(50)?.checked_add(84)? == bytes.len()).then_some(n)
}

/// Points, facets and solid names as they are read.
#[derive(Default)]
struct Indexed {
    points: Vec<[f64; 3]>,
    facets: Polygons,
    patch_of: Vec<u32>,
    names: Vec<String>,
    point_of: FastMap<[u64; 3], u32>,
    name_of: HashMap<String, u32>,
}

impl Indexed {
    fn add(&mut self, corners: [[f64; 3]; 3], name: &str) {
        if self.facets.start.is_empty() {
            self.facets = Polygons::new();
        }
        let patch = match self.name_of.get(name) {
            Some(&p) => p,
            None => {
                let p = self.names.len() as u32;
                self.names.push(name.to_string());
                self.name_of.insert(name.to_string(), p);
                p
            }
        };
        let ids = corners.map(|c| {
            // -0 and 0 are one point
            let c = c.map(|v| if v == 0.0 { 0.0 } else { v });
            let key = c.map(f64::to_bits);
            let next = self.points.len() as u32;
            let id = *self.point_of.entry(key).or_insert(next);
            if id == next {
                self.points.push(c);
            }
            id
        });
        self.facets.push(ids);
        self.patch_of.push(patch);
    }
}

/// The lines of an ASCII file that hold something, with their numbers.
struct Lines<'a> {
    inner: std::iter::Enumerate<std::str::Lines<'a>>,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<(usize, &'a str)> {
        for (i, l) in self.inner.by_ref() {
            let l = l.trim();
            if !l.is_empty() {
                return Some((i + 1, l));
            }
        }
        None
    }

    fn expect(&mut self, what: &str) -> Result<(usize, &'a str), MeshError> {
        self.next()
            .ok_or_else(|| broken(None, format!("the file ends where {what} was expected")))
    }

    /// The next line, which must be the words of `words`.
    fn words(&mut self, words: &str) -> Result<(), MeshError> {
        let (n, l) = self.expect(words)?;
        let same = l
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .eq(words.split_whitespace().map(str::to_string));
        if same {
            Ok(())
        } else {
            Err(broken(Some(n), format!("expected `{words}`, found `{l}`")))
        }
    }
}

/// `line` without the keyword `word` it starts with (in any case), or
/// `None` when it does not start with it.
fn keyword<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let head = line.get(..word.len())?;
    let rest = &line[word.len()..];
    (head.eq_ignore_ascii_case(word) && (rest.is_empty() || rest.starts_with(char::is_whitespace)))
        .then(|| rest.trim())
}

fn xyz(n: usize, text: &str) -> Result<[f64; 3], MeshError> {
    let mut it = text.split_whitespace();
    let mut next = || {
        it.next()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(|| broken(Some(n), "expected three finite coordinates"))
    };
    let p = [next()?, next()?, next()?];
    if it.next().is_some() {
        return Err(broken(Some(n), "more than three coordinates"));
    }
    Ok(p)
}

fn parse_ascii(text: &str, s: &mut Indexed) -> Result<(), MeshError> {
    let mut lines = Lines {
        inner: text.lines().enumerate(),
    };
    while let Some((n, l)) = lines.next() {
        let name = keyword(l, "solid")
            .ok_or_else(|| broken(Some(n), format!("expected `solid`, found `{l}`")))?;
        let patch = if name.is_empty() { SURFACE } else { name };
        loop {
            let (n, l) = lines.expect("`facet normal` or `endsolid`")?;
            if keyword(l, "endsolid").is_some() {
                break;
            }
            let normal = keyword(l, "facet")
                .and_then(|r| keyword(r, "normal"))
                .ok_or_else(|| {
                    broken(
                        Some(n),
                        format!("expected `facet normal` or `endsolid`, found `{l}`"),
                    )
                })?;
            // the normal is checked, not used: the corners' order says
            // which side the facet faces
            xyz(n, normal)?;
            lines.words("outer loop")?;
            let mut corners = [[0.0; 3]; 3];
            for c in &mut corners {
                let (n, l) = lines.expect("`vertex`")?;
                let v = keyword(l, "vertex")
                    .ok_or_else(|| broken(Some(n), format!("expected `vertex`, found `{l}`")))?;
                *c = xyz(n, v)?;
            }
            lines.words("endloop")?;
            lines.words("endfacet")?;
            s.add(corners, patch);
        }
    }
    Ok(())
}

/// `name` as a hand-off name: ASCII letters, digits, `_` and `-` kept,
/// any other character `_`; `patch` when nothing is left (KoflCraft
/// `handoff_name`).
pub fn handoff_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if n.is_empty() { "patch".into() } else { n }
}

/// Patches of the solid names `names`: hand-off names, made unique with
/// a suffix, the solid's name kept as `source_name` when it differs,
/// the role guessed from it (KoflCraft `patches_from_names`).
pub fn patches_from_names(names: &[String]) -> Vec<Patch> {
    let mut used: HashMap<String, usize> = HashMap::new();
    names
        .iter()
        .map(|source| {
            let mut name = handoff_name(source);
            name.truncate(MAX_NAME_LEN);
            let n = used.entry(name.clone()).or_insert(0);
            *n += 1;
            if *n > 1 {
                name = format!("{name}_{n}");
            }
            Patch {
                source_name: (&name != source).then(|| source.clone()),
                role: PatchRole::guess(source),
                name,
            }
        })
        .collect()
}

/// What is wrong with a surface (the boundary of a model without
/// cells), one warning per kind, each with its counts and the first
/// facet it was found at: open edges (`MESH022`), edges of more than two
/// facets (`MESH023`), edges two facets use in the same direction
/// (`MESH024`), no positive volume of a closed, consistently wound
/// surface (`MESH025`), several pieces (`MESH026`) and degenerate
/// facets (`MESH027`). The checks KoflCraft's STL import makes before it
/// meshes, but as warnings: the surface still shows.
pub fn check_surface(mesh: &Mesh) -> Vec<MeshError> {
    check_pieces(mesh, 1)
}

/// [`check_surface`] of a surface that has `expected` pieces by design (a
/// CAD model's bodies and the cavities in them): only more are a warning.
pub(crate) fn check_pieces(mesh: &Mesh, expected: usize) -> Vec<MeshError> {
    let f = &mesh.boundary;
    let p = &mesh.points;
    let mut out = Vec::new();
    // degenerate: a point twice, or no area
    let mut degenerate = (0usize, None::<usize>);
    for i in 0..f.len() {
        let n = f.get(i);
        let twice = (0..n.len()).any(|a| n[a + 1..].contains(&n[a]));
        if twice || area2(p, n) == 0.0 {
            degenerate.0 += 1;
            degenerate.1.get_or_insert(i);
        }
    }
    // every edge with its facet and direction, sorted by its two points
    let mut edges: Vec<(u32, u32, bool, u32)> = Vec::with_capacity(f.nodes.len());
    for i in 0..f.len() {
        let n = f.get(i);
        for k in 0..n.len() {
            let (a, b) = (n[k], n[(k + 1) % n.len()]);
            if a != b {
                edges.push((a.min(b), a.max(b), a < b, i as u32));
            }
        }
    }
    edges.sort_unstable();
    let mut open = (0usize, None::<u32>);
    let mut many = (0usize, None::<u32>);
    let mut turned = (0usize, None::<u32>);
    let mut pieces = Pieces::new(f.len());
    let mut at = 0;
    while at < edges.len() {
        let (a, b) = (edges[at].0, edges[at].1);
        let mut end = at + 1;
        while end < edges.len() && edges[end].0 == a && edges[end].1 == b {
            end += 1;
        }
        let run = &edges[at..end];
        for e in &run[1..] {
            pieces.join(run[0].3, e.3);
        }
        match run.len() {
            1 => {
                open.0 += 1;
                open.1.get_or_insert(run[0].3);
            }
            2 if run[0].2 == run[1].2 => {
                turned.0 += 1;
                turned.1.get_or_insert(run[0].3.min(run[1].3));
            }
            2 => {}
            _ => {
                many.0 += 1;
                many.1.get_or_insert(run[0].3);
            }
        }
        at = end;
    }
    let first = |f: Option<u32>| f.map_or(String::new(), |f| format!(", the first at facet {f}"));
    if open.0 > 0 {
        out.push(MeshError::new(
            "MESH022",
            format!(
                "the surface is not closed: {} open edges{}",
                open.0,
                first(open.1)
            ),
        ));
    }
    if many.0 > 0 {
        out.push(MeshError::new(
            "MESH023",
            format!(
                "the surface is not manifold: {} edges belong to more than two facets{}",
                many.0,
                first(many.1)
            ),
        ));
    }
    if turned.0 > 0 {
        out.push(MeshError::new(
            "MESH024",
            format!(
                "the facets are wound both ways: {} edges are used twice in the same direction{}",
                turned.0,
                first(turned.1)
            ),
        ));
    }
    // The enclosed volume (divergence theorem, a fan of each facet)
    // means something only for a closed surface wound one way.
    if open.0 == 0 && many.0 == 0 && turned.0 == 0 && !f.is_empty() {
        let v = volume(p, f);
        let b = mesh.bounds();
        let size: f64 = (0..3).map(|k| b.max[k] - b.min[k]).fold(0.0, f64::max);
        if v <= 1e-12 * size.powi(3) {
            out.push(MeshError::new(
                "MESH025",
                format!(
                    "the closed surface encloses a volume of {v:.6e}: its facets are wound inward or it is flat"
                ),
            ));
        }
    }
    let n = pieces.count();
    if n > expected.max(1) {
        out.push(MeshError::new(
            "MESH026",
            format!("the surface is in {n} pieces that share no edge"),
        ));
    }
    if degenerate.0 > 0 {
        out.push(MeshError::new(
            "MESH027",
            format!(
                "{} degenerate facets (a corner twice, or no area){}",
                degenerate.0,
                first(degenerate.1.map(|i| i as u32))
            ),
        ));
    }
    out
}

/// Twice the area of polygon `n` (a fan from its first point).
fn area2(p: &[[f64; 3]], n: &[u32]) -> f64 {
    let mut s = [0.0; 3];
    for k in 1..n.len().saturating_sub(1) {
        let c = cross(
            sub(p[n[k] as usize], p[n[0] as usize]),
            sub(p[n[k + 1] as usize], p[n[0] as usize]),
        );
        for a in 0..3 {
            s[a] += c[a];
        }
    }
    (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()
}

/// The volume a closed surface encloses, positive when its polygons
/// face outward: the sum of the signed tetrahedra from the origin (taken
/// at the first point, so that far-off models lose no digits).
fn volume(p: &[[f64; 3]], f: &Polygons) -> f64 {
    let o = p[f.get(0)[0] as usize];
    let mut v = 0.0;
    for n in f.iter() {
        let a = sub(p[n[0] as usize], o);
        for k in 1..n.len().saturating_sub(1) {
            let b = sub(p[n[k] as usize], o);
            let c = sub(p[n[k + 1] as usize], o);
            let x = cross(b, c);
            v += a[0] * x[0] + a[1] * x[1] + a[2] * x[2];
        }
    }
    v / 6.0
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Facets joined into pieces by the edges they share (union-find with
/// path halving).
struct Pieces {
    up: Vec<u32>,
}

impl Pieces {
    fn new(n: usize) -> Self {
        Self {
            up: (0..n as u32).collect(),
        }
    }

    fn root(&mut self, mut i: u32) -> u32 {
        while self.up[i as usize] != i {
            let g = self.up[self.up[i as usize] as usize];
            self.up[i as usize] = g;
            i = g;
        }
        i
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.up[a.max(b) as usize] = a.min(b);
        }
    }

    fn count(&mut self) -> usize {
        (0..self.up.len() as u32)
            .filter(|&i| self.root(i) == i)
            .count()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The unit box as ASCII STL, its six sides as the solids `names`
    /// (one name per side; the same name twice joins those sides).
    pub(crate) fn box_ascii(names: [&str; 6]) -> String {
        let mut s = String::new();
        for (side, name) in box_sides().iter().zip(names) {
            s += &format!("solid {name}\n");
            for t in side {
                s += "  facet normal 0 0 0\n    outer loop\n";
                for c in t {
                    s += &format!("      vertex {} {} {}\n", c[0], c[1], c[2]);
                }
                s += "    endloop\n  endfacet\n";
            }
            s += &format!("endsolid {name}\n");
        }
        s
    }

    /// The unit box as binary STL.
    pub(crate) fn box_binary() -> Vec<u8> {
        let tris: Vec<[[f64; 3]; 3]> = box_sides().into_iter().flatten().collect();
        binary(&tris)
    }

    pub(crate) fn binary(tris: &[[[f64; 3]; 3]]) -> Vec<u8> {
        // a header that starts like ASCII, as some exporters write it
        let mut b = b"solid exported by a CAD tool".to_vec();
        b.resize(80, b' ');
        b.extend((tris.len() as u32).to_le_bytes());
        for t in tris {
            b.extend([0u8; 12]);
            for c in t {
                for v in c {
                    b.extend((*v as f32).to_le_bytes());
                }
            }
            b.extend([0u8; 2]);
        }
        b
    }

    /// The six sides of the unit box, two triangles each, wound outward.
    pub(crate) fn box_sides() -> [[[[f64; 3]; 3]; 2]; 6] {
        let q = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| [[a, b, c], [a, c, d]];
        [
            q([0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]), // z = 0
            q([0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]), // z = 1
            q([0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]), // y = 0
            q([0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]), // y = 1
            q([0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]), // x = 0
            q([1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]), // x = 1
        ]
    }

    fn codes(m: &Mesh) -> Vec<&'static str> {
        m.warnings.iter().map(|w| w.code).collect()
    }

    const SIDES: [&str; 6] = ["bottom", "top", "front", "back", "inlet", "outlet"];

    /// Invariant: the ASCII and the binary STL of the same box give the
    /// same points, facets in file order and no warning; corners are
    /// welded to the box's 8 points. Breaks if welding is dropped (36
    /// points), facets are reordered, or the binary header starting with
    /// `solid` sends a binary file to the ASCII parser. The fixtures
    /// test the files on disk; this one the two layouts against each
    /// other.
    #[test]
    fn ascii_and_binary_give_the_same_box() {
        let a = read_stl_bytes(box_ascii(SIDES).as_bytes()).unwrap();
        let b = read_stl_bytes(&box_binary()).unwrap();
        assert_eq!(a.points.len(), 8);
        assert_eq!(a.points, b.points);
        assert_eq!(a.boundary, b.boundary);
        assert_eq!(a.boundary.len(), 12);
        assert_eq!(a.cell_count(), 0);
        assert!(a.warnings.is_empty(), "{:?}", a.warnings);
        assert!(b.warnings.is_empty(), "{:?}", b.warnings);
        assert_eq!(a.metadata["stl_format"], "ascii");
        assert_eq!(b.metadata["stl_format"], "binary");
        assert_eq!(b.patches, [Patch::new(SURFACE, PatchRole::Unspecified)]);
        assert_eq!(b.boundary_patch, [0; 12]);
        assert_eq!(a.metadata["stl_sha256"].len(), 64);
    }

    /// Invariant: every solid is a patch in the order first met, solids
    /// of one name join, the patch of facet i is the solid it was in,
    /// names become hand-off names with the solid's name kept, and roles
    /// come from the names as KoflCraft guesses them. Breaks if a
    /// repeated name made a second patch (KoflCraft would number the
    /// patches differently and a patch map would not fit) or the roles
    /// were taken from the exact name only.
    #[test]
    fn solids_become_patches() {
        let names = ["walls", "walls", "Main Inlet", "back wall", "inlet", "x"];
        let m = read_stl_bytes(box_ascii(names).as_bytes()).unwrap();
        let got: Vec<_> = m
            .patches
            .iter()
            .map(|p| (p.name.as_str(), p.role, p.source_name.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("walls", PatchRole::Wall, None),
                ("Main_Inlet", PatchRole::Inlet, Some("Main Inlet")),
                ("back_wall", PatchRole::Wall, Some("back wall")),
                ("inlet", PatchRole::Inlet, None),
                ("x", PatchRole::Unspecified, None),
            ]
        );
        assert_eq!(m.boundary_patch, [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4]);
        let s = m.summary();
        assert_eq!(s.patches[0].faces, 4);
    }

    /// Invariant: names that become the same hand-off name are made
    /// unique by a suffix, and a solid without a name is `surface`.
    #[test]
    fn hand_off_names_are_unique() {
        let p = patches_from_names(&["west inlet".into(), "west/inlet".into(), "".into()]);
        let n: Vec<_> = p.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(n, ["west_inlet", "west_inlet_2", "patch"]);
        let text = "solid\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid\n";
        let m = read_stl_bytes(text.as_bytes()).unwrap();
        assert_eq!(m.patches[0].name, SURFACE);
    }

    /// Invariant: an open box, a flipped facet, an inward box, two boxes
    /// and a degenerate facet each open with their own warning and keep
    /// every facet in its place. Breaks if a check refuses the surface
    /// (the plan says report, never refuse) or a degenerate facet is
    /// dropped (the patch of every later facet would be off by one).
    #[test]
    fn checks_warn_and_keep_every_facet() {
        let sides: Vec<[[f64; 3]; 3]> = box_sides().into_iter().flatten().collect();
        // open: the top missing
        let open: Vec<_> = sides
            .iter()
            .enumerate()
            .filter(|(i, _)| *i / 2 != 1)
            .map(|(_, t)| *t)
            .collect();
        let m = read_stl_bytes(&binary(&open)).unwrap();
        assert_eq!(codes(&m), ["MESH022"]);
        assert!(
            m.warnings[0].message.contains("4 open edges"),
            "{}",
            m.warnings[0].message
        );
        // one facet flipped
        let mut flip = sides.clone();
        flip[3].swap(1, 2);
        assert_eq!(codes(&read_stl_bytes(&binary(&flip)).unwrap()), ["MESH024"]);
        // all inward
        let inward: Vec<_> = sides.iter().map(|t| [t[0], t[2], t[1]]).collect();
        assert_eq!(
            codes(&read_stl_bytes(&binary(&inward)).unwrap()),
            ["MESH025"]
        );
        // two boxes apart
        let mut two = sides.clone();
        two.extend(sides.iter().map(|t| t.map(|c| [c[0] + 3.0, c[1], c[2]])));
        assert_eq!(codes(&read_stl_bytes(&binary(&two)).unwrap()), ["MESH026"]);
        // a degenerate facet in the middle stays there; its edges make
        // the box non-manifold or open, which is also said
        let mut degen = sides.clone();
        degen.insert(5, [[0., 0., 0.], [0.5, 0., 0.], [1., 0., 0.]]);
        let m = read_stl_bytes(&binary(&degen)).unwrap();
        assert_eq!(m.boundary.len(), 13);
        assert!(codes(&m).contains(&"MESH027"));
        assert!(m.warnings.iter().any(|w| w.message.contains("facet 5")));
        // a box sharing an edge with another: non-manifold
        let mut touch = sides.clone();
        touch.extend(
            sides
                .iter()
                .map(|t| t.map(|c| [c[0] + 1.0, c[1] + 1.0, c[2]])),
        );
        assert!(codes(&read_stl_bytes(&binary(&touch)).unwrap()).contains(&"MESH023"));
    }

    /// Invariant: broken files give MESH021 (or MESH010 for no facets)
    /// with the line, never a panic; a binary file whose count does not
    /// fit its size is refused before anything is allocated from the
    /// count. Every input here is also in the broken-input corpus test.
    #[test]
    fn broken_files_give_codes() {
        for (text, code, has) in [
            ("", "MESH010", ""),
            ("solid a\nendsolid a\n", "MESH010", ""),
            ("hello\n", "MESH021", "line 1"),
            (
                "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0\n",
                "MESH021",
                "line 4",
            ),
            (
                "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 nan\n",
                "MESH021",
                "finite",
            ),
            (
                "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\n",
                "MESH021",
                "ends",
            ),
            (
                "solid a\nfacet normal 0 0 1\nloop\n",
                "MESH021",
                "outer loop",
            ),
        ] {
            let e = read_stl_bytes(text.as_bytes()).unwrap_err();
            assert_eq!(e.code, code, "{text:?}: {e}");
            assert!(e.message.contains(has), "{text:?}: {e}");
        }
        let mut b = box_binary();
        b.pop();
        b[0] = 0xff; // not UTF-8 either
        let e = read_stl_bytes(&b).unwrap_err();
        assert_eq!(e.code, "MESH021");
        assert!(e.message.contains("declares 12 facets"), "{e}");
        let mut huge = vec![0xffu8; 84];
        huge[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(read_stl_bytes(&huge).unwrap_err().code, "MESH021");
    }

    fn fixture(rel: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures")
            .join(rel)
    }

    /// Invariant: the fixtures on disk open with the facets, patches and
    /// warnings `make_stl.py` made them with, KoflCraft's unit box with
    /// KoflCraft's patch names (solid names with spaces kept as source
    /// names), and the file's name, path and BLAKE3 recorded. Breaks if
    /// the reader and the generator drift apart, or `mesh.open`'s path
    /// stops sending `.stl` here.
    #[test]
    fn fixtures_open_as_made() {
        let open = |f: &str| crate::read(&fixture(&format!("stl/{f}"))).unwrap();
        let named = open("box-named.stl");
        let names: Vec<_> = named.patches.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["bottom", "top", "front", "back", "inlet", "outlet"]);
        assert!(named.warnings.is_empty());
        assert_eq!(named.metadata["stl_name"], "box-named.stl");
        assert_eq!(named.file_blake3.len(), 1);
        let binary = open("box-binary.stl");
        assert_eq!(
            (binary.points.clone(), binary.boundary.clone()),
            (named.points.clone(), named.boundary.clone())
        );
        assert_eq!(codes(&open("box-open.stl")), ["MESH022"]);
        assert_eq!(codes(&open("box-flipped.stl")), ["MESH024"]);
        let cyl = open("cylinder.stl");
        assert_eq!((cyl.points.len(), cyl.boundary.len()), (130, 256));
        assert!(cyl.warnings.is_empty(), "{:?}", cyl.warnings);
        let kofl = open("koflcraft-unit-box.stl");
        assert!(kofl.warnings.is_empty());
        let p = &kofl.patches[0];
        assert_eq!(
            (p.name.as_str(), p.role, p.source_name.as_deref()),
            ("west_inlet", PatchRole::Inlet, Some("west inlet"))
        );
    }

    /// Invariant: no prefix of an ASCII or a binary STL panics; each
    /// opens or gives a registered code (the broken-input corpus of the
    /// STL reader: every cut of the fixtures, KoflCraft SW-17).
    #[test]
    fn every_cut_file_gives_a_code() {
        for f in ["box-named.stl", "box-binary.stl"] {
            let b = std::fs::read(fixture(&format!("stl/{f}"))).unwrap();
            for n in 0..b.len() {
                if let Err(e) = read_stl_bytes(&b[..n]) {
                    assert!(
                        ["MESH010", "MESH021"].contains(&e.code),
                        "{f} cut at {n}: {e}"
                    );
                }
            }
        }
    }

    /// Invariant: keywords are read in any case and `-0` welds with `0`.
    #[test]
    fn upper_case_and_negative_zero() {
        let text = "SOLID Part\nFACET NORMAL 0 0 1\nOUTER LOOP\nVERTEX -0 0 0\nVERTEX 1 0 0\nVERTEX 0 1 0\nENDLOOP\nENDFACET\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 1 0\nvertex 1 0 0\nendloop\nendfacet\nENDSOLID Part\n";
        let m = read_stl_bytes(text.as_bytes()).unwrap();
        assert_eq!(m.points.len(), 4);
        assert_eq!(m.boundary.get(1)[0], 0);
        assert_eq!(m.patches[0].name, "Part");
    }
}
