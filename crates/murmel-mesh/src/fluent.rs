//! Reader for the Fluent face-based `.msh` mesh file, ASCII and binary,
//! 3D, any cell shape (polyhedra too).
//!
//! Fluent is a trademark of ANSYS, Inc.; the name is used here only to
//! name the file format. MurmelCraft is not affiliated with or endorsed by
//! ANSYS.
//!
//! Written from the public description of the format in the user guides
//! of the solvers that use it, after FoehnCraft's reader of the same
//! format (`foehncraft-mesh`, `format/fluent_msh.rs`, MIT, same author),
//! so both tools read a file alike. No ANSYS code was read. A file is a
//! list of sections in parentheses, the numbers in hexadecimal:
//!
//! ```text
//! (0 "comment")
//! (2 3)                                  dimension
//! (10 (0 1 N 0 3))                       N nodes in all
//! (10 (zone first last type 3)(          nodes first..last
//!   x y z
//! ))
//! (12 (0 1 M 0 0))                       M cells in all
//! (12 (zone first last type elemtype))   cells first..last form a cell zone
//! (13 (0 1 F 0 0))                       F faces in all
//! (13 (zone first last bctype facetype)( faces first..last of a face zone
//!   n0 n1 .. c0 c1                       nodes, then the cells on both sides
//! ))
//! (45 (zone type name)())                the type and name of a zone
//! ```
//!
//! The mesh is face-based like an OpenFOAM polyMesh: a face lists its
//! nodes and the cells `c0` and `c1` on its two sides (`c1` is 0 on the
//! boundary), so polyhedral cells come over as they are. Face types 2 to
//! 5 (fixed node count) and 0 (the count leads each face) are read.
//!
//! - Zones: a face zone of the type `interior` (`bctype` 2) holds interior
//!   faces; every other face zone is a patch of its name, with its role
//!   from its type (`wall`, `symmetry`, the inlets and outlets) or its
//!   name. A zone without a `(45 ...)` (or older `(39 ...)`) section is
//!   called `zone<id>`. Cell zones are the cell sections (`fluid`,
//!   `solid`, named from `(45 ...)`); one unnamed cell zone is `fluid`.
//! - The side of a face is decided by geometry: each face is turned so
//!   that its normal points out of its owner, so files with either
//!   orientation convention read alike.
//! - Faces between two cells in a zone that is not `interior` (baffles,
//!   interfaces) are interior faces, and periodic zones are ordinary
//!   patches; both open with the warning MESH030.
//! - Binary files: a section of index `2000 + i` (single precision) or
//!   `3000 + i` (double precision) is the binary form of the text section
//!   `i`: a text header, then the numbers as little-endian binary
//!   (coordinates as 32- or 64-bit reals, everything else as 32-bit
//!   integers), closed by the words `End of Binary Section 20xx`. Other
//!   binary sections are skipped. ASCII and binary sections may be mixed.
//! - Only 3D files are read. The extension `.msh` is shared with Gmsh: the
//!   first bytes decide, and a Gmsh file is refused by name.

use std::collections::HashMap;
use std::path::Path;

use crate::polymesh::{PatchEntry, assemble, patch_role};
use crate::{Mesh, MeshError, PatchRole, Polygons};

fn bad(message: impl Into<String>) -> MeshError {
    MeshError::new("MESH029", message)
}

/// True when `path` is a `.msh` file (Fluent's; a Gmsh `.msh` is refused
/// when read).
pub fn is_fluent(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("msh"))
        && path.is_file()
}

/// Read the Fluent mesh file `path`. Its path and BLAKE3 hash are in
/// [`Mesh::files`] and [`Mesh::file_blake3`].
pub fn read_fluent(path: &Path) -> Result<Mesh, MeshError> {
    read_fluent_with(path, true)
}

/// The parts of reading a Fluent mesh ([`crate::profile::plan`]); the
/// shares of a polyMesh, whose text and layout are alike.
const PARTS: crate::profile::Parts = &[
    ("read.file", 350.0),
    ("read.faces", 1600.0),
    ("read.cells", 350.0),
];

/// As [`read_fluent`]; without `hash` no hash is taken.
pub(crate) fn read_fluent_with(path: &Path, hash: bool) -> Result<Mesh, MeshError> {
    crate::profile::plan(PARTS);
    let io = crate::profile::span("read.file");
    let bytes = std::fs::read(path)
        .map_err(|e| MeshError::new("MESH001", format!("cannot read {}: {e}", path.display())))?;
    drop(io);
    crate::profile::check()?;
    let (mesh, digest) = std::thread::scope(|s| {
        let h = hash.then(|| s.spawn(|| crate::FileHash::Blake3.of_bytes(&bytes)));
        let mesh = read_fluent_bytes(&bytes);
        (mesh, h.map(|h| h.join().unwrap_or_default()))
    });
    let mut mesh = mesh?;
    mesh.files = vec![path.to_path_buf()];
    mesh.file_blake3 = digest.into_iter().collect();
    Ok(mesh)
}

/// The cells a Fluent file declares in its head (`(12 (0 1 M 0 0))`, or
/// the binary `(2012 (0 ...` form), for the size estimate.
pub(crate) fn cells_in_head(head: &[u8]) -> Option<u64> {
    for key in [&b"(12 (0 "[..], b"(2012 (0 ", b"(3012 (0 "] {
        if let Some(at) = memchr::memmem::find(head, key) {
            let rest = &head[at + key.len()..];
            let end = rest.iter().position(|&b| b == b')')?;
            let words: Vec<&str> = std::str::from_utf8(&rest[..end])
                .ok()?
                .split_ascii_whitespace()
                .collect();
            return u64::from_str_radix(words.get(1)?, 16).ok();
        }
    }
    None
}

/// `n` items declared, refused when more than `len` bytes could hold
/// (a broken count would otherwise allocate too much).
fn declared(n: usize, len: usize, what: &str) -> Result<usize, MeshError> {
    if n > len {
        Err(MeshError::new(
            "MESH004",
            format!("{what}: {n} declared, more than the file's {len} bytes can hold"),
        ))
    } else {
        Ok(n)
    }
}

/// The bytes between the parenthesis at `at` and its partner, and the
/// position after the partner. Quoted strings may hold parentheses.
fn balanced(t: &[u8], at: usize) -> Result<(&[u8], usize), MeshError> {
    let (mut depth, mut i, mut quoted) = (0usize, at, false);
    while i < t.len() {
        match t[i] {
            b'"' => quoted = !quoted,
            b'(' if !quoted => depth += 1,
            b')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Ok((&t[at + 1..i], i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    Err(bad(format!(
        "line {}: a section is not closed",
        line_of(t, at)
    )))
}

fn line_of(t: &[u8], at: usize) -> usize {
    1 + memchr::memchr_iter(b'\n', &t[..at.min(t.len())]).count()
}

fn hex(tok: &str, what: &str) -> Result<usize, MeshError> {
    usize::from_str_radix(tok, 16)
        .map_err(|_| bad(format!("{what}: '{tok}' is not a hexadecimal number")))
}

/// The leading decimal number of a section (its index) and the position
/// after it.
fn index_at(t: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut i = at;
    while i < t.len() && t[i].is_ascii_whitespace() {
        i += 1;
    }
    let s = i;
    while i < t.len() && t[i].is_ascii_digit() {
        i += 1;
    }
    let n = std::str::from_utf8(&t[s..i]).ok()?.parse().ok()?;
    Some((n, i))
}

/// A text section: its index, its header list and its data list (if any).
struct Section<'a> {
    index: usize,
    header: Vec<&'a str>,
    data: Option<&'a str>,
}

fn section(body: &str, line: usize) -> Result<Section<'_>, MeshError> {
    let body = body.trim_start();
    let end = body
        .find(|c: char| c.is_ascii_whitespace() || c == '(')
        .unwrap_or(body.len());
    let index: usize = body[..end]
        .parse()
        .map_err(|_| bad(format!("line {line}: a section needs a number first")))?;
    let rest = &body[end..];
    let header;
    let mut data = None;
    match rest.find('(') {
        Some(h) if index != 0 && index != 1 => {
            let (head, after) = balanced(rest.as_bytes(), h)?;
            header = std::str::from_utf8(head)
                .map_err(|_| bad(format!("line {line}: the header is not text")))?
                .split_ascii_whitespace()
                .collect();
            let tail = &rest[after..];
            if let Some(d) = tail.find('(') {
                let (bytes, _) = balanced(tail.as_bytes(), d)?;
                data = Some(
                    std::str::from_utf8(bytes)
                        .map_err(|_| bad(format!("line {line}: the data is not text")))?,
                );
            }
        }
        _ => header = rest.split_ascii_whitespace().collect(),
    }
    Ok(Section {
        index,
        header,
        data,
    })
}

/// Little-endian numbers of a binary data block, read one after the other.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    what: &'a str,
}

impl Cursor<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], MeshError> {
        let end = self.pos + N;
        let b = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| bad(format!("{}: the binary data ends too early", self.what)))?;
        self.pos = end;
        let mut a = [0u8; N];
        a.copy_from_slice(b);
        Ok(a)
    }

    /// A 32-bit integer, refused when negative.
    fn int(&mut self) -> Result<usize, MeshError> {
        let v = i32::from_le_bytes(self.take()?);
        usize::try_from(v).map_err(|_| bad(format!("{}: a negative number ({v})", self.what)))
    }

    fn real(&mut self, double: bool) -> Result<f64, MeshError> {
        Ok(if double {
            f64::from_le_bytes(self.take()?)
        } else {
            f32::from_le_bytes(self.take()?) as f64
        })
    }
}

/// What the sections give, gathered over the file.
#[derive(Default)]
struct Gathered {
    n_nodes: usize,
    n_cells: usize,
    n_faces: usize,
    points: Vec<[f64; 3]>,
    /// zone, first, last
    cell_ranges: Vec<(usize, usize, usize)>,
    face_zone_type: HashMap<usize, usize>,
    /// The faces as the file gives them: nodes (from 0), zone, c0, c1
    /// (cells from 1, 0 for none).
    faces: Polygons,
    face_zone: Vec<usize>,
    c0: Vec<usize>,
    c1: Vec<usize>,
    /// `(45 ...)` by zone id as written: (type, name)
    names: HashMap<String, (String, String)>,
    periodic: bool,
}

/// The header number `i` of a node, cell or face section.
fn header_hex(header: &[&str], i: usize, place: &str) -> Result<usize, MeshError> {
    hex(header.get(i).copied().unwrap_or(""), place)
}

impl Gathered {
    /// Nodes `first..=last` of a node section; `None` when the section only
    /// declares the count (zone 0) and so has no data.
    fn node_range(
        &mut self,
        header: &[&str],
        len: usize,
        place: &str,
    ) -> Result<Option<(usize, usize)>, MeshError> {
        let (zone, first, last) = (
            header_hex(header, 0, place)?,
            header_hex(header, 1, place)?,
            header_hex(header, 2, place)?,
        );
        if let Some(nd) = header.get(4).and_then(|v| v.parse::<usize>().ok())
            && nd != 3
        {
            return Err(bad(format!(
                "{place}: nodes with {nd} coordinates: only 3D meshes are read"
            )));
        }
        let last = declared(last, len, &format!("{place}: nodes"))?;
        if zone == 0 {
            self.n_nodes = last;
            self.points.resize(self.n_nodes, [0.0; 3]);
            return Ok(None);
        }
        if last > self.points.len() {
            if self.n_nodes == 0 {
                self.points.resize(last, [0.0; 3]);
            } else {
                return Err(bad(format!(
                    "{place}: nodes up to {last} but only {} are declared",
                    self.n_nodes
                )));
            }
        }
        Ok(Some((first.max(1), last)))
    }

    /// A cell section; returns its zone, its count and whether its cells
    /// are of mixed type (then the element types follow as data).
    fn cells(
        &mut self,
        header: &[&str],
        len: usize,
        place: &str,
    ) -> Result<(usize, usize, bool), MeshError> {
        let (zone, first, last) = (
            header_hex(header, 0, place)?,
            header_hex(header, 1, place)?,
            header_hex(header, 2, place)?,
        );
        let last = declared(last, len, &format!("{place}: cells"))?;
        if zone == 0 {
            self.n_cells = last;
            return Ok((0, 0, false));
        }
        let ty = header
            .get(4)
            .and_then(|v| usize::from_str_radix(v, 16).ok());
        if matches!(ty, Some(1 | 3)) {
            return Err(bad(format!(
                "{place}: triangular or quadrilateral cells: only 3D meshes are read"
            )));
        }
        self.cell_ranges.push((zone, first, last));
        Ok((zone, (last + 1).saturating_sub(first), ty == Some(0)))
    }

    /// The header of a face section: `(zone, count, face type)`, or `None`
    /// for the declaration of the count (zone 0).
    fn face_header(
        &mut self,
        header: &[&str],
        place: &str,
    ) -> Result<Option<(usize, usize, usize)>, MeshError> {
        let (zone, first, last) = (
            header_hex(header, 0, place)?,
            header_hex(header, 1, place)?,
            header_hex(header, 2, place)?,
        );
        if zone == 0 {
            self.n_faces = last;
            return Ok(None);
        }
        let (bc, ftype) = (header_hex(header, 3, place)?, header_hex(header, 4, place)?);
        self.face_zone_type.insert(zone, bc);
        let count = (last + 1)
            .checked_sub(first)
            .ok_or_else(|| bad(format!("{place}: a face section ends before it starts")))?;
        Ok(Some((zone, count, ftype)))
    }

    /// `count` faces of `zone`, their numbers from `num` (hexadecimal text
    /// or binary integers).
    fn faces(
        &mut self,
        zone: usize,
        count: usize,
        ftype: usize,
        place: &str,
        num: &mut dyn FnMut(&str) -> Result<usize, MeshError>,
    ) -> Result<(), MeshError> {
        self.face_zone.reserve(count);
        self.c0.reserve(count);
        self.c1.reserve(count);
        let mut nodes = Vec::with_capacity(8);
        for _ in 0..count {
            let nn = match ftype {
                0 | 5 => num("node count")?,
                2..=4 => ftype,
                _ => return Err(bad(format!("{place}: unknown face type {ftype}"))),
            };
            if !(3..=256).contains(&nn) {
                return Err(bad(format!("{place}: a face with {nn} nodes")));
            }
            nodes.clear();
            for _ in 0..nn {
                let n = num("node")?;
                if n == 0 || n > u32::MAX as usize {
                    return Err(bad(format!("{place}: a face refers to node {n}")));
                }
                nodes.push((n - 1) as u32);
            }
            let (c0, c1) = (num("cell")?, num("cell")?);
            self.faces.push(nodes.iter().copied());
            self.face_zone.push(zone);
            self.c0.push(c0);
            self.c1.push(c1);
        }
        Ok(())
    }

    /// A text section.
    fn text(&mut self, s: &Section<'_>, len: usize, line: usize) -> Result<(), MeshError> {
        let place = format!("line {line}");
        match s.index {
            2 => {
                let dim: usize = s
                    .header
                    .first()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| bad(format!("{place}: the dimension is missing")))?;
                if dim != 3 {
                    return Err(bad(format!(
                        "the file is {dim}D: only 3D meshes are read (extrude a 2D mesh in the \
                         mesher)"
                    )));
                }
            }
            10 => {
                let Some((first, last)) = self.node_range(&s.header, len, &place)? else {
                    return Ok(());
                };
                let Some(d) = s.data else { return Ok(()) };
                let mut it = d.split_ascii_whitespace();
                for i in first..=last {
                    let mut p = [0.0; 3];
                    for c in &mut p {
                        *c = it
                            .next()
                            .ok_or_else(|| bad(format!("{place}: too few node coordinates")))?
                            .parse()
                            .map_err(|_| {
                                bad(format!("{place}: a node coordinate is not a number"))
                            })?;
                    }
                    self.points[i - 1] = p;
                }
            }
            12 => {
                self.cells(&s.header, len, &place)?;
            }
            13 => {
                let Some((zone, count, ftype)) = self.face_header(&s.header, &place)? else {
                    return Ok(());
                };
                let Some(d) = s.data else { return Ok(()) };
                let count = declared(count, d.len(), &format!("{place}: faces"))?;
                let mut it = d.split_ascii_whitespace();
                let mut num = |what: &str| -> Result<usize, MeshError> {
                    let tok = it
                        .next()
                        .ok_or_else(|| bad(format!("{place}: a face ends too early ({what})")))?;
                    hex(tok, &place)
                };
                self.faces(zone, count, ftype, &place, &mut num)?;
            }
            18 => self.periodic = true,
            39 | 45 => {
                // (45 (id type name)()): the type may be left out
                match s.header.as_slice() {
                    [id, kind, name, ..] => {
                        self.names.insert(
                            id.to_ascii_lowercase(),
                            (kind.to_ascii_lowercase(), name.to_string()),
                        );
                    }
                    [id, name] => {
                        self.names
                            .insert(id.to_ascii_lowercase(), (String::new(), name.to_string()));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A binary section `(2xxx (header)(data)End of Binary Section 2xxx)`
    /// (single precision) or `3xxx` (double precision) that starts at `at`
    /// with its index ending at `after`; returns the position after it.
    fn binary(
        &mut self,
        t: &[u8],
        at: usize,
        index: usize,
        after: usize,
    ) -> Result<usize, MeshError> {
        let place = format!("section {index} at byte {at}");
        let double = index / 1000 == 3;
        let kind = index % 1000;
        let unclosed = || bad(format!("{place}: the section is not closed"));
        // the header: text in parentheses
        let h = after
            + t[after..]
                .iter()
                .position(|c| !c.is_ascii_whitespace())
                .ok_or_else(unclosed)?;
        if t[h] != b'(' {
            return Err(bad(format!("{place}: the header is missing")));
        }
        let (head, mut pos) = balanced(t, h)?;
        let header: Vec<&str> = std::str::from_utf8(head)
            .map_err(|_| bad(format!("{place}: the header is not text")))?
            .split_ascii_whitespace()
            .collect();
        // the data block, if any: '(' bytes ')'
        while pos < t.len() && t[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < t.len() && t[pos] == b'(' {
            let mut c = Cursor {
                bytes: &t[pos + 1..],
                pos: 0,
                what: &place,
            };
            match kind {
                10 => {
                    if let Some((first, last)) = self.node_range(&header, t.len(), &place)? {
                        let need =
                            (last + 1).saturating_sub(first) * 3 * if double { 8 } else { 4 };
                        declared(need, c.bytes.len(), &format!("{place}: nodes"))?;
                        for i in first..=last {
                            for x in &mut self.points[i - 1] {
                                *x = c.real(double)?;
                            }
                        }
                    }
                }
                12 => {
                    let (zone, count, mixed) = self.cells(&header, t.len(), &place)?;
                    if zone != 0 && mixed {
                        // the element type of every cell: not needed
                        let need = count
                            .checked_mul(4)
                            .ok_or_else(|| bad(format!("{place}: too many cells")))?;
                        declared(need, c.bytes.len(), &format!("{place}: cells"))?;
                        c.pos = need;
                    }
                }
                13 => {
                    if let Some((zone, count, ftype)) = self.face_header(&header, &place)? {
                        // a face takes at least 5 integers of 4 bytes
                        declared(count, c.bytes.len() / 20, &format!("{place}: faces"))?;
                        self.faces(zone, count, ftype, &place, &mut |_| c.int())?;
                    }
                }
                18 => {
                    // periodic face pairs: two integers each
                    self.periodic = true;
                    let (first, last) = (
                        header_hex(&header, 0, &place)?,
                        header_hex(&header, 1, &place)?,
                    );
                    let need = (last + 1)
                        .saturating_sub(first)
                        .checked_mul(8)
                        .ok_or_else(|| bad(format!("{place}: too many periodic faces")))?;
                    declared(need, c.bytes.len(), &format!("{place}: periodic faces"))?;
                    c.pos = need;
                }
                _ => {
                    // a section not needed here: its data end before the
                    // closing words
                    let end = memchr::memmem::find(c.bytes, b"End of Binary Section").ok_or_else(
                        || {
                            bad(format!(
                                "{place}: the end of the binary section is not found"
                            ))
                        },
                    )?;
                    c.pos = c.bytes[..end]
                        .iter()
                        .rposition(|&b| b == b')')
                        .ok_or_else(|| bad(format!("{place}: the data block is not closed")))?;
                }
            }
            pos += 1 + c.pos;
            if t.get(pos) != Some(&b')') {
                return Err(bad(format!(
                    "{place}: the binary data do not end where the header says"
                )));
            }
            pos += 1;
        } else {
            match kind {
                10 => {
                    self.node_range(&header, t.len(), &place)?;
                }
                12 => {
                    self.cells(&header, t.len(), &place)?;
                }
                13 => {
                    self.face_header(&header, &place)?;
                }
                _ => {}
            }
        }
        // the closing words "End of Binary Section 2xxx" and ')'
        let close = memchr::memchr(b')', &t[pos..]).ok_or_else(unclosed)?;
        if t[pos..pos + close].contains(&b'(') {
            return Err(unclosed());
        }
        Ok(pos + close + 1)
    }
}

/// The role of a face zone: `wall` and `symmetry` (and `axis`) by its
/// type; else by its name as for an OpenFOAM patch (inlet, outlet, wall,
/// symmetry, interface in the name); else the inlets and outlets by type.
fn zone_role(kind: &str, name: &str) -> PatchRole {
    match kind {
        "wall" => return PatchRole::Wall,
        "symmetry" | "axis" => return PatchRole::Symmetry,
        _ => {}
    }
    match patch_role(name, "") {
        PatchRole::Unspecified => {}
        role => return role,
    }
    if kind.contains("inlet") || kind.contains("intake") {
        PatchRole::Inlet
    } else if kind.contains("outlet") || kind == "outflow" || kind.contains("exhaust") {
        PatchRole::Outlet
    } else if kind == "interface" {
        PatchRole::Interface
    } else {
        PatchRole::Unspecified
    }
}

/// The zone type of a face zone's `bctype` number, for a zone without a
/// `(45 ...)` section.
fn bc_kind(bc: usize) -> &'static str {
    match bc {
        2 => "interior",
        3 => "wall",
        4 => "pressure-inlet",
        5 => "pressure-outlet",
        7 => "symmetry",
        8 => "periodic-shadow",
        9 => "pressure-far-field",
        10 => "velocity-inlet",
        12 => "periodic",
        14 => "fan",
        20 => "mass-flow-inlet",
        24 => "interface",
        31 => "parent",
        36 => "outflow",
        37 => "axis",
        _ => "",
    }
}

/// Read a Fluent mesh from the bytes of its file.
pub fn read_fluent_bytes(t: &[u8]) -> Result<Mesh, MeshError> {
    let start = t.iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(0);
    if t[start..].starts_with(b"$MeshFormat") {
        return Err(bad(
            "this .msh is a Gmsh file; MurmelCraft imports Fluent .msh files (FoehnCraft reads \
             Gmsh files)",
        ));
    }
    let parse = crate::profile::span("read.faces");
    crate::profile::expect(t.len() as u64);
    let mut g = Gathered {
        faces: Polygons::new(),
        ..Gathered::default()
    };
    let (mut binary, mut double) = (false, false);
    let mut pos = 0usize;
    let mut counted = 0usize;
    while let Some(off) = t[pos..].iter().position(|c| !c.is_ascii_whitespace()) {
        let at = pos + off;
        crate::profile::advance((at - counted) as u64);
        counted = at;
        if t[at] != b'(' {
            return Err(bad(format!(
                "line {}: expected a section in parentheses (is this a Fluent .msh file?)",
                line_of(t, at)
            )));
        }
        match index_at(t, at + 1) {
            Some((index, after)) if (2000..4000).contains(&index) => {
                binary = true;
                double |= index >= 3000;
                pos = g.binary(t, at, index, after)?;
            }
            Some((0 | 1, _)) => {
                // comments and headers: any bytes
                pos = balanced(t, at)?.1;
            }
            _ => {
                let (body, next) = balanced(t, at)?;
                pos = next;
                let line = line_of(t, at);
                let body = std::str::from_utf8(body)
                    .map_err(|_| bad(format!("line {line}: the section is not text")))?;
                let s = section(body, line)?;
                g.text(&s, t.len(), line)?;
            }
        }
    }
    crate::profile::advance((t.len() - counted) as u64);
    drop(parse);
    crate::profile::check()?;
    let _cells = crate::profile::span("read.cells");
    let Gathered {
        mut n_cells,
        n_faces,
        points,
        cell_ranges,
        face_zone_type,
        faces,
        face_zone,
        c0,
        c1,
        names,
        periodic,
        ..
    } = g;
    let mut warnings = Vec::new();

    let nf = faces.len();
    if nf == 0 {
        return Err(bad("the file has no faces (section 13)"));
    }
    if n_faces != 0 && n_faces != nf {
        return Err(bad(format!(
            "{n_faces} faces are declared but {nf} are given"
        )));
    }
    let max_cell = c0.iter().chain(&c1).copied().max().unwrap_or(0);
    if n_cells == 0 {
        n_cells = max_cell;
    }
    if max_cell > n_cells {
        return Err(bad(format!(
            "a face refers to cell {max_cell}, beyond the {n_cells} cells"
        )));
    }
    if n_cells == 0 || n_cells > u32::MAX as usize - 1 {
        return Err(bad(format!("the file declares {n_cells} cells")));
    }
    if let Some(f) = (0..nf).find(|&f| faces.get(f).iter().any(|&n| n as usize >= points.len())) {
        return Err(bad(format!(
            "a face of zone {} refers to a node beyond the {} nodes",
            face_zone[f],
            points.len()
        )));
    }

    let name_of = |z: usize| -> Option<&(String, String)> {
        names
            .get(&format!("{z:x}"))
            .or_else(|| names.get(&z.to_string()))
    };
    let zone_name = |z: usize| -> String {
        name_of(z)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| format!("zone{z}"))
    };
    let interior_zone = |z: usize| face_zone_type.get(&z) == Some(&2);

    // Cell centres, the mean of the centres of the faces around a cell,
    // decide which way each face turns.
    let fcentre: Vec<[f64; 3]> = faces
        .iter()
        .map(|f| {
            let mut c = [0.0; 3];
            for &n in f {
                for (a, b) in c.iter_mut().zip(points[n as usize]) {
                    *a += b;
                }
            }
            c.map(|v| v / f.len() as f64)
        })
        .collect();
    let mut centre = vec![[0.0f64; 3]; n_cells];
    let mut count = vec![0u32; n_cells];
    for f in 0..nf {
        for c in [c0[f], c1[f]] {
            if c > 0 {
                for (a, b) in centre[c - 1].iter_mut().zip(fcentre[f]) {
                    *a += b;
                }
                count[c - 1] += 1;
            }
        }
    }
    if let Some(c) = count.iter().position(|&n| n == 0) {
        return Err(bad(format!("cell {} has no faces", c + 1)));
    }
    for (c, &n) in centre.iter_mut().zip(&count) {
        *c = c.map(|v| v / n as f64);
    }
    drop(count);

    // Owner and neighbour of each face, from 0; the owner is the cell the
    // face's normal points out of.
    let mut own = vec![0i64; nf];
    let mut nei = vec![-1i64; nf];
    let mut reverse = vec![false; nf];
    let mut baffles: Vec<usize> = Vec::new();
    for f in 0..nf {
        let (mut a, mut b) = (c0[f], c1[f]);
        let z = face_zone[f];
        if a == 0 && b == 0 {
            return Err(bad(format!("a face of zone {} has no cell", zone_name(z))));
        }
        if a == 0 {
            std::mem::swap(&mut a, &mut b);
        }
        if a == b {
            return Err(bad(format!("a face has the cell {a} on both sides")));
        }
        if b == 0 && interior_zone(z) {
            return Err(bad(format!(
                "a face of the interior zone '{}' has only one cell",
                zone_name(z)
            )));
        }
        if b != 0 && !interior_zone(z) && !baffles.contains(&z) {
            baffles.push(z);
        }
        let nodes = faces.get(f);
        let n = newell(&points, nodes);
        let out = std::array::from_fn::<f64, 3, _>(|i| fcentre[f][i] - centre[a - 1][i]);
        reverse[f] = n[0] * out[0] + n[1] * out[1] + n[2] * out[2] < 0.0;
        own[f] = a as i64 - 1;
        if b != 0 {
            nei[f] = b as i64 - 1;
        }
    }
    drop((fcentre, centre));

    // OpenFOAM's layout: the interior faces first in file order, then the
    // boundary faces zone by zone, the zones in the order of the file.
    let mut zones_in_order: Vec<usize> = Vec::new();
    for f in 0..nf {
        if nei[f] < 0 && !zones_in_order.contains(&face_zone[f]) {
            zones_in_order.push(face_zone[f]);
        }
    }
    let mut order: Vec<usize> = (0..nf).filter(|&f| nei[f] >= 0).collect();
    let n_internal = order.len();
    let mut patches = Vec::with_capacity(zones_in_order.len());
    let mut by_zone: HashMap<usize, Vec<usize>> = HashMap::new();
    for f in (0..nf).filter(|&f| nei[f] < 0) {
        by_zone.entry(face_zone[f]).or_default().push(f);
    }
    for &z in &zones_in_order {
        let list = by_zone.remove(&z).unwrap_or_default();
        let name = zone_name(z);
        let kind = match name_of(z) {
            Some((k, _)) if !k.is_empty() => k.clone(),
            _ => bc_kind(face_zone_type.get(&z).copied().unwrap_or(0)).to_string(),
        };
        patches.push(PatchEntry {
            role: zone_role(&kind, &name),
            name,
            kind,
            n_faces: list.len() as i64,
            start: order.len() as i64,
        });
        order.extend(list);
    }
    let mut sorted = Polygons::new();
    sorted.nodes.reserve(faces.nodes.len());
    sorted.start.reserve(nf);
    let mut owner = Vec::with_capacity(nf);
    let mut neighbour = Vec::with_capacity(n_internal);
    for (k, &f) in order.iter().enumerate() {
        let nodes = faces.get(f);
        if reverse[f] {
            sorted.push(nodes.iter().rev().copied());
        } else {
            sorted.push(nodes.iter().copied());
        }
        owner.push(own[f]);
        if k < n_internal {
            neighbour.push(nei[f]);
        }
    }
    drop((faces, own, nei, reverse));

    for z in &baffles {
        warnings.push(MeshError::new(
            "MESH030",
            format!(
                "zone '{}' has faces between two cells (a baffle or interface): they are \
                 interior faces",
                zone_name(*z)
            ),
        ));
    }
    if periodic {
        warnings.push(MeshError::new(
            "MESH030",
            "periodic zones are read as ordinary patches",
        ));
    }

    // Cell zones in the order of the file; one unnamed zone is `fluid`.
    let mut zone_ids: Vec<usize> = Vec::new();
    for r in &cell_ranges {
        if !zone_ids.contains(&r.0) {
            zone_ids.push(r.0);
        }
    }
    let mut zones: Vec<(String, Vec<i64>)> = zone_ids
        .iter()
        .map(|&z| {
            let name = name_of(z).map(|(_, n)| n.clone()).unwrap_or_else(|| {
                if zone_ids.len() == 1 {
                    "fluid".into()
                } else {
                    format!("zone{z}")
                }
            });
            (name, Vec::new())
        })
        .collect();
    for &(z, first, last) in &cell_ranges {
        if last > n_cells {
            return Err(bad(format!(
                "a cell zone reaches cell {last}, beyond {n_cells}"
            )));
        }
        let zi = zone_ids.iter().position(|&o| o == z).unwrap_or(0);
        zones[zi]
            .1
            .extend((first.max(1)..=last).map(|c| c as i64 - 1));
    }

    let mut mesh = assemble(points, sorted, &owner, &neighbour, &patches, &zones)?;
    if mesh.cell_count() != n_cells {
        return Err(bad(format!(
            "the faces reach {} of the {n_cells} cells",
            mesh.cell_count()
        )));
    }
    mesh.warnings = warnings;
    mesh.metadata
        .insert("source_format".into(), "fluent".into());
    mesh.metadata.insert(
        "fluent_format".into(),
        match (binary, double) {
            (false, _) => "ASCII",
            (true, false) => "binary, single precision",
            (true, true) => "binary, double precision",
        }
        .into(),
    );
    for p in &patches {
        if !p.kind.is_empty() {
            mesh.metadata
                .insert(format!("fluent_zone_type.{}", p.name), p.kind.clone());
        }
    }
    Ok(mesh)
}

/// The area vector of a polygon (Newell's method).
fn newell(points: &[[f64; 3]], nodes: &[u32]) -> [f64; 3] {
    let mut s = [0.0f64; 3];
    for i in 0..nodes.len() {
        let p = points[nodes[i] as usize];
        let q = points[nodes[(i + 1) % nodes.len()] as usize];
        s[0] += (p[1] - q[1]) * (p[2] + q[2]);
        s[1] += (p[2] - q[2]) * (p[0] + q[0]);
        s[2] += (p[0] - q[0]) * (p[1] + q[1]);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polymesh::tests::{check_topology, volume};
    use crate::{CellKind, read_polymesh};
    use std::path::PathBuf;

    fn fixture(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures")
            .join(rel)
    }

    fn total_volume(m: &Mesh) -> f64 {
        (0..m.cell_count()).map(|c| volume(m, c)).sum()
    }

    /// Patch names, roles and face counts, in order.
    fn patches(m: &Mesh) -> Vec<(String, PatchRole, usize)> {
        m.summary()
            .patches
            .iter()
            .map(|p| (p.name.clone(), p.role, p.faces))
            .collect()
    }

    fn zones(m: &Mesh) -> Vec<(String, usize)> {
        m.summary()
            .zones
            .iter()
            .map(|z| (z.name.clone(), z.cells))
            .collect()
    }

    /// Invariant: FoehnCraft's Fluent channel (the polyMesh channel of
    /// `openfoam/channel_ascii` written as a .msh) reads as the same mesh
    /// as the polyMesh: 16 closed hexahedra turned outward, the same
    /// volume, cell zones `right` and `left`, patches with the roles of
    /// their zone types or names, the binary file and the file with every
    /// face turned round alike. Breaks if the faces were taken in the
    /// file's orientation (the flipped file turns inward), the zone names
    /// of (45 ...) were lost, or the binary sections were misread. No
    /// other test reads a Fluent file whole.
    #[test]
    fn channel_reads_as_the_polymesh() {
        let foam = read_polymesh(&fixture("openfoam/channel_ascii")).unwrap();
        for file in [
            "channel_hex.msh",
            "channel_hex_binary.msh",
            "channel_hex_flipped.msh",
        ] {
            let path = fixture(&format!("fluent/{file}"));
            let m = read_fluent(&path).unwrap();
            check_topology(&m);
            assert_eq!(m.cell_count(), 16, "{file}");
            assert_eq!(m.cell_count(), foam.cell_count());
            assert_eq!(m.unique_faces, foam.unique_faces);
            assert!(
                (total_volume(&m) - total_volume(&foam)).abs() < 1e-5,
                "{file}"
            );
            assert!(m.cell_kind.iter().all(|&k| k == CellKind::Hexahedron));
            assert_eq!(zones(&m), [("right".into(), 8), ("left".into(), 8)]);
            assert_eq!(
                patches(&m),
                [
                    ("inlet".into(), PatchRole::Inlet, 4),
                    ("outlet".into(), PatchRole::Outlet, 4),
                    ("walls".into(), PatchRole::Wall, 16),
                    ("sides".into(), PatchRole::Symmetry, 16),
                ]
            );
            assert_eq!(m.files, [path]);
            assert_eq!(m.file_blake3.len(), 1);
            assert!(m.warnings.is_empty());
            assert_eq!(m.metadata["source_format"], "fluent");
            assert_eq!(m.metadata["fluent_zone_type.walls"], "wall");
        }
        let fmt = |f: &str| read_fluent(&fixture(f)).unwrap().metadata["fluent_format"].clone();
        assert_eq!(fmt("fluent/channel_hex.msh"), "ASCII");
        assert_eq!(
            fmt("fluent/channel_hex_binary.msh"),
            "binary, single precision"
        );
    }

    /// Invariant: true polyhedra (mixed faces, the node count leading
    /// each face) read as the polyMesh they came from, in ASCII and in
    /// double-precision binary with a skipped section; one unnamed cell
    /// zone is `fluid`. Breaks if face type 0 or the 3012/3059 sections
    /// were misread.
    #[test]
    fn polyhedra_read_as_the_polymesh() {
        let foam = read_polymesh(&fixture("openfoam/dual_polyhedra")).unwrap();
        for file in ["dual_polyhedra.msh", "dual_polyhedra_binary.msh"] {
            let m = read_fluent(&fixture(&format!("fluent/{file}"))).unwrap();
            check_topology(&m);
            assert_eq!(m.cell_count(), foam.cell_count(), "{file}");
            assert_eq!(m.summary().cell_kinds, foam.summary().cell_kinds);
            assert!(
                (total_volume(&m) - total_volume(&foam)).abs() < 1e-9,
                "{file}"
            );
            assert_eq!(m.zones.len(), 1);
        }
        let b = read_fluent(&fixture("fluent/dual_polyhedra_binary.msh")).unwrap();
        assert_eq!(b.metadata["fluent_format"], "binary, double precision");
    }

    /// Invariant: `mesh.open` reaches the reader by the extension, and
    /// the size estimate reads the declared cells from the head. Breaks if
    /// the dispatch in `read_results_with` lost the .msh branch.
    #[test]
    fn read_and_estimate_by_extension() {
        let path = fixture("fluent/channel_hex.msh");
        assert_eq!(crate::read(&path).unwrap().cell_count(), 16);
        assert_eq!(crate::estimate::estimate(&path).unwrap().cells, 16);
        let bin = fixture("fluent/dual_polyhedra_binary.msh");
        assert_eq!(crate::estimate::estimate(&bin).unwrap().cells, 0x51);
    }

    fn code(text: &str) -> &'static str {
        match read_fluent_bytes(text.as_bytes()) {
            Ok(m) if m.warnings.is_empty() => "ok",
            Ok(m) => m.warnings[0].code,
            Err(e) => e.code,
        }
    }

    /// A tetrahedron: 4 nodes, 1 cell, 4 faces in one wall zone.
    const TET: &str = "(0 \"tet\")\n(2 3)\n(10 (0 1 4 0 3))\n(12 (0 1 1 0 0))\n(13 (0 1 4 0 0))\n\
        (10 (1 1 4 1 3)(\n0 0 0\n1 0 0\n0 1 0\n0 0 1\n))\n(12 (2 1 1 1 2))\n\
        (13 (3 1 4 3 3)(\n1 3 2 1 0\n1 2 4 1 0\n1 4 3 1 0\n2 3 4 1 0\n))\n(45 (3 wall box)())\n";

    /// The broken-input corpus of the Fluent reader (AGENTS.md: the input
    /// of every reader failure joins it). Each case gives its code, never
    /// a panic or a huge allocation.
    #[test]
    fn broken_inputs_give_codes() {
        let with = |from: &str, to: &str| {
            assert!(TET.contains(from), "{from}");
            TET.replacen(from, to, 1)
        };
        assert_eq!(code(TET), "ok");
        let m = read_fluent_bytes(TET.as_bytes()).unwrap();
        check_topology(&m);
        assert_eq!(patches(&m), [("box".into(), PatchRole::Wall, 4)]);
        assert_eq!(zones(&m), [("fluid".into(), 1)]);
        // Not a Fluent file, or not 3D.
        assert_eq!(code("$MeshFormat\n4.1 0 8\n$EndMeshFormat\n"), "MESH029");
        assert_eq!(code("solid x\nendsolid x\n"), "MESH029");
        assert_eq!(code(&with("(2 3)", "(2 2)")), "MESH029");
        assert_eq!(code(&with("1 1 4 1 3)(", "1 1 4 1 2)(")), "MESH029");
        // Syntax.
        assert_eq!(code(&with("0 0 1\n))", "0 0 1\n)")), "MESH029");
        assert_eq!(code(&with("1 3 2 1 0", "1 3 g 1 0")), "MESH029");
        assert_eq!(code(&with("0 0 1\n", "0 x 1\n")), "MESH029");
        assert_eq!(code(&with("2 3 4 1 0\n", "2 3 4\n")), "MESH029");
        // Counts larger than the file (KoflCraft SW-17).
        assert_eq!(
            code(&with("(10 (0 1 4 0 3))", "(10 (0 1 fffffffff 0 3))")),
            "MESH004"
        );
        assert_eq!(
            code(&with("(12 (0 1 1 0 0))", "(12 (0 1 fffffffff 0 0))")),
            "MESH004"
        );
        assert_eq!(
            code(&with("(13 (3 1 4 3 3)", "(13 (3 1 fffffff 3 3)")),
            "MESH004"
        );
        // Indices.
        assert_eq!(code(&with("1 3 2 1 0", "1 3 9 1 0")), "MESH029");
        assert_eq!(code(&with("1 3 2 1 0", "1 3 0 1 0")), "MESH029");
        assert_eq!(code(&with("1 3 2 1 0", "1 3 2 7 0")), "MESH029");
        assert_eq!(code(&with("1 3 2 1 0", "1 3 2 0 0")), "MESH029");
        assert_eq!(code(&with("1 3 2 1 0", "1 3 2 1 1")), "MESH029");
        assert_eq!(
            code(&with("(12 (0 1 1 0 0))", "(12 (0 1 2 0 0))")),
            "MESH029"
        );
        assert_eq!(
            code(&with("(13 (0 1 4 0 0))", "(13 (0 1 5 0 0))")),
            "MESH029"
        );
        // Faces of an interior zone on one cell.
        assert_eq!(code(&with("(13 (3 1 4 3 3)", "(13 (3 1 4 2 3)")), "MESH029");
        assert_eq!(code(&with("(13 (3 1 4 3 3)", "(13 (3 1 4 3 9)")), "MESH029");
        // No faces.
        assert_eq!(code("(2 3)\n"), "MESH029");
        assert_eq!(code(""), "MESH029");
        // Binary sections cut short.
        assert_eq!(
            code("(2 3)\n(3010 (1 1 4 1 3)(\u{0}\u{0})End of Binary Section 3010)"),
            "MESH004"
        );
        assert_eq!(code("(2 3)\n(2013 (3 1 1 3 3)(\u{1}\u{0}"), "MESH004");
        // A cut-off file at every length gives a code, never a panic.
        for n in 0..TET.len() {
            let _ = read_fluent_bytes(&TET.as_bytes()[..n]);
        }
    }
}
