//! The properties of an item (UI spec, "Properties panel"): label and
//! value rows that the panel shows and `inspect.item` returns. Labels are
//! keys (`prop-<key>` in the translations); values are JSON numbers,
//! strings or arrays; units name the SI unit of a number.

use murmel_mesh::field::Location;
use murmel_mesh::units::Units;
use murmel_mesh::{Bounds, Mesh, NO_CELL};
use serde::Serialize;
use serde_json::{Value, json};

use crate::display::{Display, Item};
use crate::measure::{Anchor, MeasureKind, Measurement};
use crate::session::{OpenMesh, Validity};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub key: &'static str,
    pub value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<std::borrow::Cow<'static, str>>,
}

fn row(key: &'static str, value: impl Into<Value>) -> Row {
    Row {
        key,
        value: value.into(),
        unit: None,
    }
}

fn unit(
    key: &'static str,
    value: impl Into<Value>,
    unit: impl Into<std::borrow::Cow<'static, str>>,
) -> Row {
    Row {
        key,
        value: value.into(),
        unit: Some(unit.into()),
    }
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

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// `f` on each edge of a polygon given by its point ids in order, the
/// closing edge last, without collecting the points (millions of faces
/// go through here when the quality is computed).
fn for_edges(mesh: &Mesh, face: impl Iterator<Item = u32>, mut f: impl FnMut([f64; 3], [f64; 3])) {
    let (mut first, mut prev) = (None, None);
    for i in face {
        let b = mesh.points[i as usize];
        match prev {
            Some(a) => f(a, b),
            None => first = Some(b),
        }
        prev = Some(b);
    }
    if let (Some(a), Some(b)) = (prev, first) {
        f(a, b);
    }
}

/// Twice the vector area of a polygon (Newell), about its node average.
fn area_vector(mesh: &Mesh, face: &[u32]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for_edges(mesh, face.iter().copied(), |a, b| {
        let c = cross(a, b);
        for k in 0..3 {
            n[k] += c[k];
        }
    });
    n
}

/// Six times the signed volume a polygon spans with the origin `o`,
/// as a fan about its node average (divergence theorem).
fn signed_volume6<I>(mesh: &Mesh, face: I, o: [f64; 3]) -> f64
where
    I: IntoIterator<Item = u32>,
    I::IntoIter: Clone,
{
    let face = face.into_iter();
    let (mut c, mut k) = ([0.0; 3], 0usize);
    for i in face.clone() {
        let q = sub(mesh.points[i as usize], o);
        for d in 0..3 {
            c[d] += q[d];
        }
        k += 1;
    }
    let c = c.map(|v| v / k as f64);
    let mut v = 0.0;
    for_edges(mesh, face, |a, b| v += dot(c, cross(sub(a, o), sub(b, o))));
    v
}

/// The volume of cell `c` (faces of a VTK polyhedron point outwards; the
/// absolute value keeps an inside-out cell from cancelling others).
pub fn cell_volume(mesh: &Mesh, c: usize) -> f64 {
    let o = mesh.cell(c).next().map_or([0.0; 3], |f| {
        f.nodes
            .first()
            .map_or([0.0; 3], |&i| mesh.points[i as usize])
    });
    (mesh
        .cell(c)
        .map(|f| signed_volume6(mesh, f.oriented(), o))
        .sum::<f64>()
        / 6.0)
        .abs()
}

/// The volume the boundary encloses.
pub fn enclosed_volume(mesh: &Mesh) -> f64 {
    let o = mesh.bounds().center();
    (mesh
        .boundary
        .iter()
        .map(|f| signed_volume6(mesh, f.iter().copied(), o))
        .sum::<f64>()
        / 6.0)
        .abs()
}

/// Area, mean normal, spread and bounds of the boundary faces of patch `p`.
#[derive(Clone, Debug, PartialEq)]
pub struct PatchStats {
    pub faces: usize,
    pub area: f64,
    /// The area-weighted mean normal; `None` when the faces close on
    /// themselves (a tube or a box), where their normals cancel.
    pub mean_normal: Option<[f64; 3]>,
    /// Largest angle between a face normal and the mean normal, degrees.
    pub spread_deg: Option<f64>,
    pub bounds: Bounds,
}

pub fn patch_stats(mesh: &Mesh, p: u32) -> PatchStats {
    let mut faces = 0;
    let mut area = 0.0;
    let mut sum = [0.0; 3];
    let mut normals = Vec::new();
    let mut b = Bounds::empty();
    for (f, face) in mesh.boundary.iter().enumerate() {
        if mesh.boundary_patch.get(f) != Some(&p) {
            continue;
        }
        faces += 1;
        let n = area_vector(mesh, face);
        let a = 0.5 * norm(n);
        area += a;
        for k in 0..3 {
            sum[k] += 0.5 * n[k];
        }
        if a > 0.0 {
            normals.push(n.map(|v| 0.5 * v / a));
        }
        for &i in face {
            b.add(mesh.points[i as usize]);
        }
    }
    let l = norm(sum);
    let mean = (l > 1e-6 * area).then(|| sum.map(|v| v / l));
    let spread = mean.map(|m| {
        normals
            .iter()
            .map(|n| dot(*n, m).clamp(-1.0, 1.0).acos().to_degrees())
            .fold(0.0, f64::max)
    });
    PatchStats {
        faces,
        area,
        mean_normal: mean,
        spread_deg: spread,
        bounds: b,
    }
}

/// Centre (area-weighted, from the fan about the node average) and area
/// vector of a polygon; the area vector follows the node order.
pub fn face_centre_area(mesh: &Mesh, face: &[u32]) -> ([f64; 3], [f64; 3]) {
    face_centre_area_of(mesh, face.iter().copied())
}

/// [`face_centre_area`] of a face given by its points in order (a cell's
/// face in the cell's own turn: [`murmel_mesh::CellFace::oriented`]).
pub fn face_centre_area_of<I>(mesh: &Mesh, face: I) -> ([f64; 3], [f64; 3])
where
    I: IntoIterator<Item = u32>,
    I::IntoIter: Clone,
{
    let face = face.into_iter();
    let (mut m, mut k) = ([0.0; 3], 0usize);
    for i in face.clone() {
        let q = mesh.points[i as usize];
        for d in 0..3 {
            m[d] += q[d];
        }
        k += 1;
    }
    if k == 0 {
        return ([0.0; 3], [0.0; 3]);
    }
    let m = m.map(|v| v / k as f64);
    let mut s = [0.0; 3];
    let mut c = [0.0; 3];
    let mut total = 0.0;
    for_edges(mesh, face, |a, b| {
        let n = cross(sub(a, m), sub(b, m));
        let w = norm(n);
        for d in 0..3 {
            s[d] += 0.5 * n[d];
            c[d] += w * (m[d] + a[d] + b[d]) / 3.0;
        }
        total += w;
    });
    let centre = if total > 0.0 { c.map(|v| v / total) } else { m };
    (centre, s)
}

/// The centroid of cell `c`: the volume-weighted centroids of the
/// pyramids its faces span with the average of the face centres.
pub fn cell_centroid(mesh: &Mesh, c: usize) -> [f64; 3] {
    cell_centroid_in(mesh, c, &mut Vec::new())
}

/// [`cell_centroid`] with the face centres and areas kept in `faces`, so
/// a loop over every cell allocates once.
pub(crate) fn cell_centroid_in(
    mesh: &Mesh,
    c: usize,
    faces: &mut Vec<([f64; 3], [f64; 3])>,
) -> [f64; 3] {
    faces.clear();
    faces.extend(mesh.cell(c).map(|f| face_centre_area(mesh, f.nodes)));
    if faces.is_empty() {
        return [0.0; 3];
    }
    let k = faces.len() as f64;
    let apex = [0, 1, 2].map(|d| faces.iter().map(|f| f.0[d]).sum::<f64>() / k);
    let (mut vol, mut acc) = (0.0, [0.0; 3]);
    for (fc, s) in faces.iter() {
        let v = dot(*s, sub(*fc, apex)).abs() / 3.0;
        vol += v;
        for d in 0..3 {
            acc[d] += v * (0.75 * fc[d] + 0.25 * apex[d]);
        }
    }
    if vol > 0.0 {
        acc.map(|v| v / vol)
    } else {
        apex
    }
}

/// Non-orthogonality (degrees) and skewness of distinct face `u`, given
/// the centroids of its owner and neighbour. Non-orthogonality is the
/// angle between the face's area vector and the vector joining the cell
/// centres (to the face centre on the boundary); skewness is the distance
/// from the face centre to where that line crosses the face plane, over
/// the length of the line (Jasak, "Error analysis and estimation for the
/// finite volume method", PhD thesis, Imperial College 1996, ch. 3;
/// Ferziger and Perić, "Computational methods for fluid dynamics",
/// sec. 8.6). Skewness is `None` on the boundary.
pub fn face_quality(
    centre: [f64; 3],
    area: [f64; 3],
    owner: [f64; 3],
    neighbour: Option<[f64; 3]>,
) -> (f64, Option<f64>) {
    let d = sub(neighbour.unwrap_or(centre), owner);
    let (ld, la) = (norm(d), norm(area));
    if ld <= 0.0 || la <= 0.0 {
        return (0.0, None);
    }
    let cos = (dot(d, area) / (ld * la)).abs().clamp(0.0, 1.0);
    let non_ortho = cos.acos().to_degrees();
    let skew = neighbour.and_then(|_| {
        let dn = dot(d, area);
        (dn.abs() > 0.0).then(|| {
            let t = dot(sub(centre, owner), area) / dn;
            let hit = [0, 1, 2].map(|k| owner[k] + t * d[k]);
            norm(sub(centre, hit)) / ld
        })
    });
    (non_ortho, skew)
}

fn round(v: f64, digits: i32) -> f64 {
    let s = 10f64.powi(digits);
    (v * s).round() / s
}

/// `v` to six significant digits.
fn sig(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return 0.0;
    }
    round(v, 5 - v.abs().log10().floor() as i32)
}

fn vec3(v: [f64; 3], digits: i32) -> Value {
    json!(v.map(|x| round(x, digits) + 0.0))
}

/// The rows of region `k`: its shape, whether it is on, and what it
/// takes (cells, halo, points and the size of that part of the model).
fn region_rows(display: &Display, k: usize) -> Vec<Row> {
    use crate::region::Shape;
    let Some(r) = display.regions.get(k) else {
        return Vec::new();
    };
    let mut v = vec![
        row("name", format!("{}", k + 1)),
        row("shape", r.shape.kind()),
        row("enabled", r.enabled),
    ];
    if r.shape.cuts_flat() {
        v.push(row("mode", r.cut.key()));
        // A flat sphere between the nodes shows whole cells.
        if display
            .region_cells
            .as_ref()
            .filter(|rc| rc.regions == display.regions)
            .is_some_and(|rc| rc.whole_instead.get(k) == Some(&true))
        {
            v.push(row("shown_as", crate::ClipMode::Crinkle.key()));
        }
    }
    match &r.shape {
        Shape::Box { center, size } => {
            v.push(unit("centre", vec3(*center, 6), "m"));
            v.push(unit("size", vec3(*size, 6), "m"));
        }
        Shape::Sphere { center, radius } => {
            v.push(unit("centre", vec3(*center, 6), "m"));
            v.push(unit("radius", round(*radius, 6), "m"));
        }
        Shape::Slab {
            origin,
            normal,
            thickness,
        } => {
            v.push(unit("origin", vec3(*origin, 6), "m"));
            v.push(row("normal", vec3(*normal, 4)));
            v.push(unit("thickness", round(*thickness, 6), "m"));
        }
        Shape::Zone { zone } => v.push(row("zone", zone.clone())),
        Shape::Patch { patch, layers } => {
            v.push(row("patch", patch.clone()));
            v.push(row("layers", *layers));
        }
        Shape::Cells { cells, rings } => {
            v.push(row("seed_cells", cells.len()));
            v.push(row("rings", *rings));
        }
    }
    if let Some(e) = display
        .region_cells
        .as_ref()
        .filter(|rc| rc.regions == display.regions)
        .and_then(|rc| rc.estimates.get(k))
    {
        v.push(row("cells", e.cells));
        v.push(row("halo_cells", e.halo));
        v.push(row("vertices", e.points));
        v.push(unit(
            "model_size",
            round(e.bytes as f64 / (1024.0 * 1024.0), 1),
            "MiB",
        ));
    }
    v.push(row("current_region", display.current_region() == Some(k)));
    v
}

/// The rows of streamline set `k`: what it traces from where, and how
/// its lines ended.
fn stream_rows(open: &OpenMesh, display: &Display, k: usize) -> Vec<Row> {
    use crate::stream::{Look, Seed};
    let m = &open.mesh;
    let Some(st) = display.streams.get(k) else {
        return Vec::new();
    };
    let p3 = |p: [f64; 3]| -> Vec<f64> { p.iter().map(|&x| round(x, 6)).collect() };
    let mut v = vec![
        row("name", format!("{}", k + 1)),
        row("field", st.field.clone()),
        row("enabled", st.enabled),
        row("seed", st.seed.key()),
    ];
    match &st.seed {
        Seed::Line { from, to } => {
            v.push(unit("seed_from", p3(*from), "m"));
            v.push(unit("seed_to", p3(*to), "m"));
        }
        Seed::Sphere { centre, radius } => {
            v.push(unit("centre", p3(*centre), "m"));
            v.push(unit("radius", round(*radius, 6), "m"));
        }
        Seed::Patch { patch } => v.push(row("patch", patch.clone())),
        Seed::Plane { origin, normal } => {
            v.push(unit("origin", p3(*origin), "m"));
            v.push(row("normal", p3(*normal)));
        }
    }
    v.extend([
        row("seeds_wanted", st.count),
        row("direction", st.direction.key()),
        unit("length_limit", round(st.length_limit(m), 6), "m"),
        row("look", st.look.key()),
    ]);
    if st.look == Look::Tubes {
        v.push(unit("tube_radius", round(st.tube_radius(m), 6), "m"));
    }
    v.push(row("arrowheads", st.arrowheads));
    v.push(match &st.color {
        None => row("color", "solid"),
        Some(c) => {
            let vector = open.fields.get(&c.name).is_some_and(|f| f.is_vector());
            row("color_by", c.title(vector))
        }
    });
    let traced = display
        .stream_traces
        .as_ref()
        .and_then(|t| t.0.get(k).cloned().flatten())
        .filter(|t| t.fits(st));
    if let Some(t) = traced {
        if let Some(p) = &t.problem {
            v.push(row("problem", p.clone()));
        }
        v.extend([
            row("seeds_placed", t.seeds),
            row("seeds_outside", t.outside),
            row("lines", t.lines.len()),
            row("points", t.points),
            row("ended_left", t.ends.left),
            row("ended_slow", t.ends.slow),
            row("ended_length", t.ends.length),
            row("ended_steps", t.ends.steps),
        ]);
        if t.ends.lost > 0 {
            v.push(row("ended_lost", t.ends.lost));
        }
        if t.ends.unread > 0 {
            v.push(row("ended_unread", t.ends.unread));
        }
        if let Some(n) = t.blocks {
            v.push(row("stream_blocks", n));
        }
    } else if st.enabled && open.overview.is_some() && open.blocks.is_none() {
        // traced through the blocks of the file, on a thread of its own
        v.push(row("tracing", true));
    }
    v.push(row("current_stream", display.current_stream() == Some(k)));
    v
}

/// The rows of an overview's enabled slice or iso-surface `item` about
/// its exact faces ([`crate::cut_blocks`]): the blocks they were cut
/// through, or that they are being cut, or that the item shows on the
/// preview grid and why.
fn cut_rows(open: &OpenMesh, display: &Display, item: Item) -> Vec<Row> {
    if open.overview.is_none() || open.blocks.is_some() {
        return Vec::new();
    }
    if crate::cut_blocks::alone(display, item).is_none() {
        return Vec::new();
    }
    let s = &open.surface;
    match crate::cut_blocks::of(display, item, s.origin, s.value_origin) {
        Some(c) if c.faces.is_some() => vec![row("cut_blocks", c.blocks)],
        Some(c) => {
            let mut v = vec![row("on_preview", true)];
            if let Some(p) = &c.problem {
                v.push(row("problem", p.message.clone()));
            }
            v
        }
        None => vec![row("cutting", true)],
    }
}

/// `rows` of a model in `unit`: the lengths, areas and volumes are the
/// numbers of its file, so they are named in that unit.
pub fn in_unit(mut rows: Vec<Row>, unit: Units) -> Vec<Row> {
    if unit != Units::Metres {
        for r in &mut rows {
            let power = match r.unit.as_deref() {
                Some("m") => "",
                Some("m²") => "²",
                Some("m³") => "³",
                _ => continue,
            };
            r.unit = Some(format!("{}{power}", unit.name()).into());
        }
    }
    rows
}

/// The rows of `item` in the open mesh.
pub fn rows(open: &OpenMesh, display: &Display, item: Item) -> Vec<Row> {
    in_unit(rows_in_metres(open, display, item), open.unit())
}

/// The rows of `item`, with the units of a mesh in metres.
fn rows_in_metres(open: &OpenMesh, display: &Display, item: Item) -> Vec<Row> {
    let m = &open.mesh;
    let ev = open.evidence.as_ref();
    match item {
        Item::Mesh => {
            let file = open
                .path
                .file_name()
                .map_or(String::new(), |f| f.to_string_lossy().into_owned());
            let format = open.source().describe(&open.domain().metadata);
            let mut v = vec![row("file", file), row("format", format)];
            if let Some(ver) = ev
                .and_then(|e| e.koflcraft_version.clone())
                .or_else(|| m.metadata.get("koflcraft_version").cloned())
            {
                v.push(row("koflcraft_version", ver));
            }
            if let Some(g) = ev.and_then(|e| e.generator.clone()) {
                v.push(row("generator", g));
            }
            v.push(row("validity", open.validity.key()));
            if let Validity::Failed(why) = &open.validity {
                v.push(row("validity_problems", why.join("; ")));
            }
            // An overview's cells are the file's, in its blocks.
            v.push(row("cells", open.cells()));
            if let Some(o) = &open.overview {
                v.push(row("blocks", o.blocks.len()));
            }
            // The blocks read for the regions, and the halo read with them.
            if let Some(b) = &open.blocks {
                v.push(row("blocks_read", b.subset.blocks.len()));
                v.push(row("halo_cells", b.halo_cells()));
            }
            if m.cell_count() > 0 {
                v.push(row(
                    "faces_interior",
                    m.unique_faces.saturating_sub(m.boundary.len()),
                ));
            }
            v.push(row("faces_boundary", m.boundary.len()));
            v.push(row("vertices", m.points.len()));
            if crate::patches::editable(open) {
                let b = m.bounds();
                let size = [0, 1, 2].map(|k| b.max[k] - b.min[k]);
                v.push(unit("size", vec3(size, 6), "m"));
            }
            if m.cell_count() > 0 {
                let cells: f64 = (0..m.cell_count()).map(|c| cell_volume(m, c)).sum();
                v.push(unit("volume", round(cells, 9), "m³"));
                if cells > 0.0 {
                    let err = (cells - enclosed_volume(m)).abs() / cells;
                    v.push(row("volume_error", format!("{err:.1e}")));
                }
            }
            if let Some(n) = ev.and_then(|e| e.inverted_faces) {
                v.push(row("inverted_faces", n));
            }
            let (cells, faces) = display.visible_counts(m);
            v.push(row("visible_cells", cells));
            v.push(row("visible_faces", faces));
            v.push(row("digest", open.digest.clone()));
            v
        }
        Item::Patch(p) => {
            let Some(patch) = m.patches.get(p as usize) else {
                return Vec::new();
            };
            let s = patch_stats(m, p);
            let ep = ev.and_then(|e| e.patch(&patch.name));
            let mut v = vec![
                row("name", patch.name.clone()),
                row("role", patch.role.name()),
            ];
            if let Some(t) = ep.and_then(|e| e.foehncraft_type.clone()) {
                v.push(row("foehncraft_type", t));
            }
            if let Some(t) = m
                .metadata
                .get(&format!("openfoam_patch_type.{}", patch.name))
            {
                v.push(row("openfoam_type", t.clone()));
            }
            v.push(row("faces", s.faces));
            v.push(unit("area", round(s.area, 9), "m²"));
            v.push(row("mean_normal", s.mean_normal.map(|n| vec3(n, 4))));
            v.push(unit(
                "normal_spread",
                s.spread_deg.map(|d| round(d, 2)),
                "°",
            ));
            if !s.bounds.is_empty() {
                v.push(unit("bounds_min", vec3(s.bounds.min, 6), "m"));
                v.push(unit("bounds_max", vec3(s.bounds.max, 6), "m"));
            }
            v.push(row("hidden", display.is_hidden(item)));
            v
        }
        Item::Zone(z) => {
            let cells: Vec<usize> = (0..m.cell_count())
                .filter(|&c| m.cell_zone.get(c) == Some(&z))
                .collect();
            let vol: f64 = cells.iter().map(|&c| cell_volume(m, c)).sum();
            vec![
                row("name", m.zones.get(z as usize).cloned().unwrap_or_default()),
                row("cells", cells.len()),
                unit("volume", round(vol, 9), "m³"),
                row("hidden", display.is_hidden(item)),
            ]
        }
        Item::Cell(c) => {
            let mut v = cell_rows(m, display, c as usize);
            // A cell of an overview's blocks: its number in the file.
            if let Some(id) = open
                .blocks
                .as_ref()
                .and_then(|b| b.subset.file_cells.get(c as usize))
            {
                v.insert(v.len().min(1), row("file_cell", *id));
            }
            v
        }
        Item::Clip(k) => {
            let Some(c) = display.clips.get(k as usize) else {
                return Vec::new();
            };
            let (offset, range) = c.offset(&m.bounds());
            vec![
                row("name", format!("{}", k + 1)),
                row("mode", c.mode.key()),
                row("enabled", c.enabled),
                row("targets", crate::targets::text(&c.targets)),
                unit("origin", vec3(c.origin, 6), "m"),
                row("normal", vec3(c.normal, 4)),
                unit("offset", round(offset, 6), "m"),
                unit("offset_min", round(range[0], 6), "m"),
                unit("offset_max", round(range[1], 6), "m"),
                row("current", display.current_clip() == Some(k as usize)),
            ]
        }
        Item::Slice(k) => {
            let Some(c) = display.slices.get(k as usize) else {
                return Vec::new();
            };
            let (offset, range) = c.plane().offset(&m.bounds());
            let mut v = vec![
                row("name", format!("{}", k + 1)),
                row("enabled", c.enabled),
                unit("origin", vec3(c.origin, 6), "m"),
                row("normal", vec3(c.normal, 4)),
                unit("offset", round(offset, 6), "m"),
                unit("offset_min", round(range[0], 6), "m"),
                unit("offset_max", round(range[1], 6), "m"),
            ];
            if c.count > 1 {
                v.push(row("count", c.count));
                v.push(unit("spacing", round(c.spacing, 6), "m"));
            }
            v.push(row(
                "current_slice",
                display.current_slice() == Some(k as usize),
            ));
            v.extend(cut_rows(open, display, item));
            v
        }
        Item::Region(k) => region_rows(display, k as usize),
        Item::Iso(k) => {
            let Some(c) = display.isos.get(k as usize) else {
                return Vec::new();
            };
            let f = open.fields.get(&c.field.name);
            let vector = f.is_some_and(|f| f.is_vector());
            let title = c.field.title(vector);
            let mut v = vec![row("name", format!("{}", k + 1)), row("field", title)];
            v.push(match f.and_then(|f| f.unit.clone()) {
                Some(u) => unit("value", c.value, u),
                None => row("value", c.value),
            });
            v.extend([
                row("enabled", c.enabled),
                row("color", c.color.key()),
                row("current_iso", display.current_iso() == Some(k as usize)),
            ]);
            v.extend(cut_rows(open, display, item));
            v
        }
        Item::Blocks => {
            let Some(b) = display.block_boxes.as_deref() else {
                return Vec::new();
            };
            vec![
                row("blocks", b.count()),
                row("blocks_read", b.read.len()),
                row("drawn", open.surface.block_boxes),
                row("enabled", display.show_blocks),
            ]
        }
        Item::Devices => {
            let (Some(v), Some(d)) = (&display.devices, display.device_data.as_deref()) else {
                return Vec::new();
            };
            let file = v
                .path
                .file_name()
                .map_or(String::new(), |f| f.to_string_lossy().into_owned());
            use murmel_mesh::devices::Part;
            vec![
                row("file", file),
                row("devices", d.count()),
                row("triangles", d.triangles()),
                row("holes", d.holes()),
                row("cones", d.cells_of(Part::Cone)),
                row(
                    "drawn",
                    open.surface.device_triangles + open.surface.device_segments,
                ),
                row("enabled", v.enabled),
            ]
        }
        Item::Parcels => {
            let (Some(v), Some(p)) = (&display.parcels, display.parcel_data.as_deref()) else {
                return Vec::new();
            };
            let file = v
                .path
                .file_name()
                .map_or(String::new(), |f| f.to_string_lossy().into_owned());
            let mut out = vec![row("file", file)];
            if let Some(c) = p.attrs.get("case") {
                out.push(row("case", c.clone()));
            }
            if let Some(l) = p.attrs.get("liquid") {
                out.push(row("liquid", l.clone()));
            }
            if let Some(t) = p.time {
                out.push(unit("time", t, "s"));
            }
            if let Some(st) = p.step {
                out.push(row("step", st));
            }
            out.extend([
                row("parcels", p.len()),
                row("drawn", open.surface.parcels),
                row("enabled", v.enabled),
            ]);
            let color = match &v.color {
                Some(c) => c.title(p.field(&c.name).is_some_and(|f| f.is_vector())),
                None => "solid".into(),
            };
            out.extend([
                row("color", color),
                row("size", v.size.key()),
                row("scale", v.scale),
            ]);
            if let Some([lo, hi]) = v.diameter {
                out.push(unit("diameter_min", lo, "m"));
                out.push(unit("diameter_max", hi, "m"));
            }
            if let Some(k) = v.injector {
                out.push(row("injector", k));
            }
            out
        }
        Item::Arrows => {
            let Some(a) = &display.arrows else {
                return Vec::new();
            };
            let f = open.fields.get(&a.field);
            let mut v = vec![
                row("field", a.field.clone()),
                row("enabled", a.enabled),
                row("on_surface", a.surface),
                row("in_plane", a.in_plane),
                row("density", a.density),
            ];
            // The spacing of the first slice shown, else on the surface.
            let spacing = display
                .slices
                .iter()
                .find(|x| x.enabled)
                .map_or_else(|| a.spacing(m), |x| a.plane_spacing(m, &x.plane()));
            v.extend([
                unit("spacing", round(spacing, 6), "m"),
                row("length", a.length.key()),
                row("scale", a.scale),
            ]);
            // With the part in the plane only, the longest arrow depends
            // on the slices (the surface reports it).
            let longest = f
                .filter(|_| !a.in_plane)
                .and_then(|_| {
                    let choice = crate::field::FieldChoice {
                        name: a.field.clone(),
                        component: crate::field::Component::Magnitude,
                    };
                    open.fields.values_cached(m, &choice)
                })
                .and_then(|v| v.range)
                .map(|r| r.1);
            if let Some(top) = longest {
                v.push(match f.and_then(|f| f.unit.clone()) {
                    Some(u) => unit("longest", top, u),
                    None => row("longest", top),
                });
            }
            v.push(row("color", a.color.key()));
            v
        }
        Item::Stream(k) => stream_rows(open, display, k as usize),
        Item::Surface(k) => {
            let Some(sv) = display.surfaces.get(k as usize) else {
                return Vec::new();
            };
            let painted = (0..m.boundary.len())
                .filter(|&b| m.boundary_patch.get(b).is_some_and(|&p| sv.keeps(m, p)))
                .count();
            let patches = if sv.patches.is_empty() {
                "all".to_string()
            } else {
                sv.patches.join(", ")
            };
            vec![
                row("name", format!("{}", k + 1)),
                row("enabled", sv.enabled),
                row("patches", patches),
                row("faces_boundary", painted),
            ]
        }
        Item::MeshSurface => {
            let g = &display.mesh_surface;
            let mut v = vec![
                row("id", item.id(m)),
                row("hidden", !display.mesh_surface_on()),
                row("look", g.look.key()),
            ];
            if g.look == crate::extract::MeshLook::SeeThrough {
                v.push(row("opacity", f64::from(g.opacity)));
            }
            if display.mesh_surface_on() {
                v.push(row("faces_boundary", open.surface.faces));
            }
            v
        }
        Item::Geometry(k) => {
            let Some(g) = display.added.get(k as usize) else {
                return Vec::new();
            };
            let mut v = vec![
                row("id", format!("geometry:{}", k + 1)),
                row("name", g.name()),
                row("file", g.path.display().to_string()),
                row("look", g.look.key()),
                row("hidden", !g.shown),
            ];
            if g.look == crate::extract::MeshLook::SeeThrough {
                v.push(row("opacity", f64::from(g.opacity)));
            }
            match &g.shape {
                Some(s) => {
                    let s = &s.0;
                    v.push(row("cells", s.cells));
                    v.push(row("faces_boundary", s.faces));
                    v.push(row("triangles", s.triangles.len()));
                    if !s.patches.is_empty() {
                        v.push(row("patches", s.patches.join(", ")));
                    }
                    if !s.bounds.is_empty() {
                        v.push(unit("bounds_min", vec3(s.bounds.min, 6), "m"));
                        v.push(unit("bounds_max", vec3(s.bounds.max, 6), "m"));
                    }
                }
                None => v.push(row("problem", "not read")),
            }
            v
        }
        Item::Cutout(k) => {
            let Some(c) = display.cutouts.get(k as usize) else {
                return Vec::new();
            };
            let mut v = vec![
                row("id", format!("cutout:{}", k + 1)),
                row("shape", c.shape.key()),
                unit("centre", vec3(c.centre, 6), "m"),
                unit("size", vec3(c.size, 6), "m"),
            ];
            if c.shape != crate::cutout::Shape::Sphere {
                v.push(row("axis", vec3(c.axis, 4)));
            }
            v.push(row("invert", c.invert));
            v.push(row("targets", crate::targets::text(&c.targets)));
            v.push(row("enabled", c.enabled));
            v
        }
        Item::Datum(k) => {
            let Some(d) = display.datums.get(k as usize) else {
                return Vec::new();
            };
            let mut v = vec![row("id", format!("datum:{}", k + 1))];
            match d.geometry {
                Some(n) => v.push(row("geometry", format!("geometry:{n}"))),
                None => {
                    v.push(row("shape", d.shape.key()));
                    v.push(unit("centre", vec3(d.centre, 6), "m"));
                    v.push(unit("size", vec3(d.size, 6), "m"));
                    if d.shape != crate::cutout::Shape::Sphere {
                        v.push(row("axis", vec3(d.axis, 4)));
                    }
                }
            }
            if let Some(f) = &display.field {
                v.push(row("field", f.name.clone()));
            }
            v.push(row("enabled", d.enabled));
            v
        }
        Item::Liquid => {
            let Some(l) = &display.liquid else {
                return Vec::new();
            };
            let mut v = vec![
                row("id", crate::liquid::LIQUID),
                row("field", l.field.clone()),
            ];
            if let Some(b) = crate::liquid::body(m, &open.fields, l) {
                let f = b.facts;
                v.push(unit("liquid_volume", sig(f.volume), "m³"));
                v.push(unit("liquid_drawn", sig(f.drawn), "m³"));
                if f.volume > 0.0 {
                    let off = 100.0 * (f.drawn - f.volume) / f.volume;
                    v.push(unit("liquid_error", round(off, 2), "%"));
                }
                v.push(row("liquid_pieces", f.pieces));
                v.push(row("liquid_bubbles", f.bubbles));
                v.push(unit("liquid_thin", round(100.0 * f.thin, 2), "%"));
                v.push(row("triangles", b.triangle_count()));
            }
            v.push(row("enabled", l.enabled));
            v
        }
        Item::Gas => {
            let Some(g) = &display.gas else {
                return Vec::new();
            };
            let mut v = vec![row("id", crate::gas::GAS)];
            for (k, p) in g.parts().filter(|(_, p)| p.enabled) {
                use crate::gas::Kind;
                let key = match k {
                    Kind::Fire => "gas_fire",
                    Kind::Glow => "gas_glow",
                    Kind::Smoke => "gas_smoke",
                    Kind::Fog => "gas_fog",
                };
                let between = format!("{}: {} … {}", p.field.name, sig(p.from), sig(p.to));
                v.push(row(key, between));
                // How deep 37 % of the light gets where it is full.
                let depth = sig(crate::gas::depth(m, p.amount));
                match k {
                    Kind::Smoke => v.push(unit("gas_smoke_depth", depth, "m")),
                    Kind::Fog => v.push(unit("gas_fog_depth", depth, "m")),
                    Kind::Fire | Kind::Glow => {}
                }
            }
            v.push(row("enabled", g.enabled));
            v
        }
        Item::Schlieren => {
            let Some(x) = &display.schlieren else {
                return Vec::new();
            };
            let i = &x.image;
            let mut v = vec![
                row("id", "schlieren"),
                row("look", i.look.key()),
                row("sensitivity", i.sensitivity),
            ];
            if i.look == crate::schlieren::Look::KnifeEdge {
                v.push(unit("angle", i.angle, "°"));
            }
            v.push(row("light", vec3(i.light, 4)));
            v.push(row("up", vec3(i.up, 4)));
            match crate::schlieren::source(&open.fields, i) {
                Ok(src) => {
                    v.push(row("source", src.field().to_string()));
                    if let crate::schlieren::Source::Density { species, .. } = &src
                        && !species.is_empty()
                    {
                        v.push(row("species", species.join(", ")));
                    }
                }
                Err(e) => v.push(row("problem", e.message())),
            }
            v.push(row("enabled", display.schlieren_shown()));
            v
        }
        Item::Face(u) => face_rows(m, display, u as usize),
        Item::Measure(n) => display.measurement(n).map_or_else(Vec::new, measure_rows),
        Item::Probe(n) => {
            let Some(p) = display.probe(n) else {
                return Vec::new();
            };
            let mut v = vec![row("id", format!("probe:{n}"))];
            if let Some(name) = &p.name {
                v.push(row("name", name.clone()));
            }
            v.extend(probe_rows(m, display, &p.at));
            v.push(row("hidden", !p.visible));
            v
        }
        Item::Kind(k) => {
            let cells = m.cell_kind.iter().filter(|&&x| x == k).count();
            let faces = m
                .boundary_owner
                .iter()
                .filter(|&&c| c != NO_CELL && m.cell_kind.get(c as usize) == Some(&k))
                .count();
            vec![
                row("name", k.name()),
                row("cells", cells),
                row("faces_boundary", faces),
                row("hidden", display.is_hidden(item)),
            ]
        }
    }
}

/// The rows of a distance or an angle: its value, the vector between
/// the points of a distance, and each point with what it snapped to.
fn measure_rows(ms: &Measurement) -> Vec<Row> {
    let mut v = vec![row("id", format!("measure:{}", ms.n))];
    if let Some(name) = &ms.name {
        v.push(row("name", name.clone()));
    }
    v.push(row("kind", ms.kind.key()));
    let points: &[(&'static str, &'static str)] = match ms.kind {
        MeasureKind::Distance => {
            v.push(unit("distance", round(ms.value(), 9), "m"));
            if let Some(d) = ms.delta() {
                v.push(unit("delta", vec3(d, 9), "m"));
            }
            &[("point_a", "snap_a"), ("point_b", "snap_b")]
        }
        MeasureKind::Angle => {
            v.push(unit("angle", round(ms.value(), 4), "°"));
            &[
                ("point_a", "snap_a"),
                ("vertex", "snap_vertex"),
                ("point_b", "snap_b"),
            ]
        }
    };
    for (a, (pk, sk)) in ms.points.iter().zip(points) {
        v.push(unit(pk, vec3(a.point, 9), "m"));
        v.push(row(sk, a.snap.key()));
    }
    v.push(row("hidden", !ms.visible));
    v
}

/// What a probe at `at` reads: the point, what it snapped to, and the
/// cell holding it (type, zone, centroid and the distance to it, volume,
/// worst non-orthogonality and skewness); only the point outside the
/// mesh.
pub fn probe_rows(m: &Mesh, display: &Display, at: &Anchor) -> Vec<Row> {
    let mut v = vec![
        unit("point", vec3(at.point, 9), "m"),
        row("snap", at.snap.key()),
    ];
    if let Some(c) = at.cell.map(|c| c as usize).filter(|&c| c < m.cell_count()) {
        v.push(row("inside", true));
        v.push(row("cell", format!("cell:{c}")));
        v.extend(probe_cell_rows(m, at.point, c));
        return v;
    }
    // On an overview: the block of the file holding it.
    match display.probe_found(at) {
        Some(f) => {
            if let Some(c) = &f.cell {
                v.push(row("inside", true));
                v.extend(c.rows.iter().cloned());
            } else {
                v.push(row("inside", false));
            }
            if let Some(e) = &f.problem {
                v.push(row("problem", format!("{}: {}", e.code, e.message)));
            }
        }
        None if display.probe_findings.is_some() => v.push(row("reading", true)),
        None => v.push(row("inside", false)),
    }
    v
}

/// A row of `key` (for rows made outside this module).
pub(crate) fn row_of(key: &'static str, value: impl Into<Value>) -> Row {
    row(key, value)
}

/// What the Properties panel shows of cell `c` of `m` holding probe
/// point `point`, from its type on.
pub(crate) fn probe_cell_rows(m: &Mesh, point: [f64; 3], c: usize) -> Vec<Row> {
    let centroid = cell_centroid(m, c);
    let (no, skew) = cell_quality(m, c);
    let zone = m
        .cell_zone
        .get(c)
        .and_then(|&z| m.zones.get(z as usize))
        .cloned()
        .unwrap_or_default();
    vec![
        row(
            "type",
            m.cell_kind.get(c).map_or("polyhedron", |k| k.name()),
        ),
        row("zone", zone),
        unit("centroid", vec3(centroid, 9), "m"),
        unit(
            "distance_to_centroid",
            round(norm(sub(point, centroid)), 9),
            "m",
        ),
        unit("volume", cell_volume(m, c), "m³"),
        unit("non_orthogonality_max", round(no, 2), "°"),
        row("skewness_max", round(skew, 4)),
    ]
}

/// The field values of `item` (UI spec to come, Properties: "Fields"):
/// a cell's own values, a boundary face's boundary values and its cell's
/// values, a probe's values at its point ([`crate::field::FieldSet::probe_values`]:
/// the cell's value plus its gradient, and a wall's boundary values). Empty for other
/// items and for a mesh without fields.
pub fn field_values(
    open: &OpenMesh,
    display: &Display,
    item: Item,
) -> Vec<crate::field::FieldValue> {
    let (m, f) = (&open.mesh, &open.fields);
    if f.is_empty() {
        return Vec::new();
    }
    match item {
        Item::Cell(c) => f.cell_values(m, c as usize),
        Item::Face(u) => {
            let mut v = match m.face_boundary.get(u as usize) {
                Some(&b) if b != NO_CELL => f.face_values(m, b as usize),
                _ => Vec::new(),
            };
            if let Some(&o) = m.face_owner.get(u as usize)
                && o != NO_CELL
            {
                v.extend(f.cell_values(m, o as usize));
            }
            v
        }
        Item::Probe(n) => display
            .probe(n)
            .map(|p| probe_values(open, display, &p.at))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The field values a probe at `at` reads
/// ([`crate::field::FieldSet::probe_values`]): in its cell of the mesh
/// shown, else, on an overview, in the cell of the block of the file
/// holding its point ([`crate::probe_blocks`]); none outside the mesh or
/// while its block is read.
pub fn probe_values(
    open: &OpenMesh,
    display: &Display,
    at: &Anchor,
) -> Vec<crate::field::FieldValue> {
    if let Some(c) = at.cell {
        return open
            .fields
            .probe_values(&open.mesh, c as usize, at.point, at.face);
    }
    display
        .probe_found(at)
        .and_then(|f| f.cell.as_ref())
        .map(|c| crate::probe_blocks::values(open, c, at))
        .unwrap_or_default()
}

/// The worst non-orthogonality (degrees) and skewness over the interior
/// faces of cell `c`, as the Properties panel shows them; boundary faces
/// do not count (see [`crate::quality`]).
pub fn cell_quality(m: &Mesh, c: usize) -> (f64, f64) {
    let centroid = cell_centroid(m, c);
    let (mut worst_no, mut worst_skew) = (0.0f64, 0.0f64);
    for f in m.cell(c) {
        let u = f.id;
        let other = m.across(u as usize, c as u32);
        let (fc, s) = face_centre_area_of(m, f.oriented());
        if other == NO_CELL {
            continue;
        }
        let nb = Some(cell_centroid(m, other as usize));
        let (no, skew) = face_quality(fc, s, centroid, nb);
        worst_no = worst_no.max(no);
        if let Some(sk) = skew {
            worst_skew = worst_skew.max(sk);
        }
    }
    (worst_no, worst_skew)
}

/// The rows of cell `c` (UI spec, Properties: a cell).
fn cell_rows(m: &Mesh, display: &Display, c: usize) -> Vec<Row> {
    if c >= m.cell_count() {
        return Vec::new();
    }
    let centroid = cell_centroid(m, c);
    let mut nodes: Vec<u32> = m.cell_points(c).collect();
    nodes.sort_unstable();
    nodes.dedup();
    let neighbours: Vec<u32> = m
        .cell_face_range(c)
        .filter_map(|f| m.cell_face_id.get(f))
        .map(|&u| m.across(u as usize, c as u32))
        .filter(|&o| o != NO_CELL)
        .collect();
    let (worst_no, worst_skew) = cell_quality(m, c);
    let mut neighbours = neighbours;
    neighbours.sort_unstable();
    neighbours.dedup();
    let kind = m.cell_kind.get(c).map_or("polyhedron", |k| k.name());
    let zone = m
        .cell_zone
        .get(c)
        .and_then(|&z| m.zones.get(z as usize))
        .cloned()
        .unwrap_or_default();
    vec![
        row("id", format!("cell:{c}")),
        row("type", kind),
        row("zone", zone),
        row("faces", m.cell_face_range(c).len()),
        row("vertices", nodes.len()),
        unit("volume", cell_volume(m, c), "m³"),
        unit("centroid", vec3(centroid, 6), "m"),
        row("neighbours", neighbours.len()),
        row(
            "neighbour_ids",
            neighbours
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        unit("non_orthogonality_max", round(worst_no, 2), "°"),
        row("skewness_max", round(worst_skew, 4)),
        row("hidden", !display.cell_visible(m, c)),
    ]
}

/// The rows of distinct face `u` (UI spec, Properties: a face).
fn face_rows(m: &Mesh, display: &Display, u: usize) -> Vec<Row> {
    if u >= m.unique_faces {
        return Vec::new();
    }
    let nodes = m.face_nodes(u);
    let (fc, s) = face_centre_area(m, nodes);
    let area = norm(s);
    let owner = m.face_owner.get(u).copied().unwrap_or(NO_CELL);
    let neighbour = m.face_neighbour.get(u).copied().unwrap_or(NO_CELL);
    let mut v = vec![row("id", format!("face:{u}"))];
    v.push(row(
        "owner",
        (owner != NO_CELL).then(|| format!("cell:{owner}")),
    ));
    if neighbour != NO_CELL {
        v.push(row("neighbour", format!("cell:{neighbour}")));
    }
    if let Some(&b) = m.face_boundary.get(u).filter(|&&b| b != NO_CELL)
        && let Some(p) = m
            .boundary_patch
            .get(b as usize)
            .and_then(|&p| m.patches.get(p as usize))
    {
        v.push(row("patch", p.name.clone()));
        v.push(row("role", p.role.name()));
    }
    v.push(unit("area", area, "m²"));
    v.push(row(
        "normal",
        (area > 0.0).then(|| vec3(s.map(|x| x / area), 4)),
    ));
    v.push(unit("centre", vec3(fc, 6), "m"));
    v.push(row("vertices", nodes.len()));
    if owner != NO_CELL {
        let oc = cell_centroid(m, owner as usize);
        let nc = (neighbour != NO_CELL).then(|| cell_centroid(m, neighbour as usize));
        let (no, skew) = face_quality(fc, s, oc, nc);
        v.push(unit("non_orthogonality", round(no, 2), "°"));
        v.push(row("skewness", skew.map(|x| round(x, 4))));
    }
    v.push(row("hidden", display.is_hidden(Item::Face(u as u32))));
    v
}

/// The value a probe shows at a glance (the maintainer's card of
/// 2026-11-24, "Shown field on label and tree"): the field colouring the
/// mesh, with the component shown, at the probe's point.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ShownValue {
    /// The legend's title: `pressure`, `|velocity|`, `velocity_x`.
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub value: f64,
}

/// What probe `p` shows of the field colouring the mesh; `None` while no
/// field colours it, outside the mesh or without a value there.
pub fn probe_shown(
    open: &OpenMesh,
    display: &Display,
    p: &crate::measure::Probe,
) -> Option<ShownValue> {
    if display.color_by != crate::display::ColorBy::Field {
        return None;
    }
    let choice = display.field.as_ref()?;
    let Some(cell) = p.at.cell else {
        // On an overview: the value read in the block holding it.
        let found = display.probe_found(&p.at)?.cell.as_ref()?;
        let v = found
            .values
            .iter()
            .find(|v| v.name == choice.name && v.location != Location::Boundary)?;
        let value = crate::field::pick_component(&v.value, choice.component);
        return value.is_finite().then(|| ShownValue {
            title: choice.title(v.value.len() > 1),
            unit: v.unit.clone(),
            value,
        });
    };
    let f = open.fields.get(&choice.name)?;
    let value = open.fields.probe_value(
        &open.mesh,
        &choice.name,
        choice.component,
        cell as usize,
        p.at.point,
    )?;
    Some(ShownValue {
        title: choice.title(f.is_vector()),
        unit: f.unit.clone(),
        value,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> Mesh {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu");
        murmel_mesh::read(&p).unwrap()
    }

    /// Invariant: the channel's cells fill the volume its boundary
    /// encloses, 8 m³ as KoflCraft's evidence says, and the patch areas
    /// match the evidence (inlet 2 m², walls 24 m²). A plane patch has one
    /// normal (spread 0).
    #[test]
    fn channel_volumes_and_patches() {
        let m = channel();
        let cells: f64 = (0..m.cell_count()).map(|c| cell_volume(&m, c)).sum();
        assert!((cells - 8.0).abs() < 1e-9, "{cells}");
        assert!((enclosed_volume(&m) - 8.0).abs() < 1e-9);
        let inlet = patch_stats(&m, 0);
        assert_eq!(inlet.faces, 85);
        assert!((inlet.area - 2.0).abs() < 1e-9);
        assert!(inlet.spread_deg.unwrap() < 1e-6);
        assert!((norm(inlet.mean_normal.unwrap()) - 1.0).abs() < 1e-9);
        // The walls are a closed tube: their normals cancel, so there is
        // no mean normal to show rather than a direction of round-off.
        let walls = patch_stats(&m, 2);
        assert!((walls.area - 24.0).abs() < 1e-9);
        assert_eq!(walls.mean_normal, None);
    }

    /// Invariant: cell centroids weighted by volume give the centroid of
    /// the channel's box (the centre of its bounds), and each cell's
    /// centroid lies inside its node bounds; a face's two cells see it the
    /// same way (same non-orthogonality). Picking shows these numbers in
    /// the Properties panel; a wrong pyramid weight would move them.
    #[test]
    fn centroids_and_face_quality() {
        let m = channel();
        let (mut vol, mut acc) = (0.0, [0.0; 3]);
        for c in 0..m.cell_count() {
            let v = cell_volume(&m, c);
            let x = cell_centroid(&m, c);
            let mut b = Bounds::empty();
            for n in m.cell_points(c) {
                b.add(m.points[n as usize]);
            }
            assert!((0..3).all(|k| x[k] >= b.min[k] - 1e-9 && x[k] <= b.max[k] + 1e-9));
            vol += v;
            for k in 0..3 {
                acc[k] += v * x[k];
            }
        }
        let want = m.bounds().center();
        for k in 0..3 {
            assert!((acc[k] / vol - want[k]).abs() < 1e-9, "{acc:?} {vol}");
        }
        // An orthogonal pair: a unit cube's face against a centre one
        // unit away is orthogonal and unskewed; offset sideways it is not.
        let (no, sk) = face_quality(
            [0.5, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0; 3],
            Some([1.0, 0.0, 0.0]),
        );
        assert!(no.abs() < 1e-9 && sk.unwrap().abs() < 1e-9);
        let (no, sk) = face_quality(
            [0.5, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0; 3],
            Some([1.0, 1.0, 0.0]),
        );
        assert!((no - 45.0).abs() < 1e-9);
        assert!((sk.unwrap() - 0.5 / 2f64.sqrt()).abs() < 1e-9);
        // The rows of a cell and of its faces are there and labelled.
        let open = crate::session::OpenMesh {
            path: "channel.vtu".into(),
            surface: Default::default(),
            mesh: std::sync::Arc::new(m.clone()),
            evidence: None,
            evidence_problem: None,
            hash: Default::default(),
            digest: String::new(),
            files: Vec::new(),
            validity: Validity::NoEvidence,
            fields: Default::default(),
            built_for: Display::default(),
            overview: None,
            block_file: None,
            blocks: None,
            unit_set: None,
        };
        let d = Display::default();
        let rows = rows(&open, &d, Item::Cell(0));
        assert_eq!(rows[0].value, json!("cell:0"));
        assert!(rows.iter().any(|r| r.key == "skewness_max"));
        let f = m.cell_face_id[m.cell_face_range(0).start];
        let rows = super::rows(&open, &d, Item::Face(f));
        assert!(rows.iter().any(|r| r.key == "owner"));
    }
}
