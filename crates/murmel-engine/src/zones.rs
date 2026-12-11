//! Problem zones of a surface prepared for meshing (requirements PM-14
//! to PM-16, `docs/heal-and-problem-zones.md`): the places where
//! KoflCraft will have trouble, each with its level, a short text and its
//! options, and the preview of the caps the dead-end gaps get.
//!
//! The zones come from the small features the shared crate found
//! ([`crate::features`]); the cap is the crate's own `cap_gaps` and
//! `apply_caps`. MurmelCraft computes nothing of its own here (PM-07,
//! PM-18): it only sorts the crate's answers into levels and draws them.
//! The capped triangles are drawn, never stored: the surface file keeps
//! the action `cap`, and `kofl mesh` caps again from the stored gap.

use std::sync::Arc;

use mesh_features::{Action, CapOptions, Kind, NotCapped, Surface};
use murmel_mesh::surface_file::FeatureLines;
use serde::Serialize;
use serde_json::{Value, json};

use crate::features::{GAP_CELLS, Settings, StoredSmall, kind_key, settings_of, small_of};

/// How much a zone matters, in the order the list shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// KoflCraft stops the mesh here (red).
    Stop,
    /// Poor cells are likely here (yellow).
    Poor,
    /// Changed by a decision: a cap, or a feature let go by hand (an
    /// outline only).
    Decided,
}

impl Level {
    pub fn key(self) -> &'static str {
        match self {
            Level::Stop => "stop",
            Level::Poor => "poor",
            Level::Decided => "decided",
        }
    }
}

/// One option of a zone (design section 4), the key `zone.set` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Cap,
    Resolve,
    Relax,
    SmallerCells,
    Cad,
    Auto,
}

impl Choice {
    pub const ALL: [Choice; 6] = [
        Choice::Cap,
        Choice::Resolve,
        Choice::Relax,
        Choice::SmallerCells,
        Choice::Cad,
        Choice::Auto,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Choice::Cap => "cap",
            Choice::Resolve => "resolve",
            Choice::Relax => "relax",
            Choice::SmallerCells => "smaller_cells",
            Choice::Cad => "cad",
            Choice::Auto => "auto",
        }
    }

    pub fn from_key(k: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|c| c.key() == k)
    }
}

/// The level of a small feature, or `None` when it is no zone (a short
/// line or a narrow face the mesh goes over, as the rule wants).
pub fn level_of(s: &StoredSmall, min_size: Option<f64>) -> Option<Level> {
    let f = &s.feature;
    match f.action {
        Action::Stop => Some(Level::Stop),
        Action::Cap => Some(Level::Decided),
        Action::Relax if s.by_hand => Some(Level::Decided),
        Action::Relax => None,
        // a resolved ring: the wall layers taper to 5 % of its width at
        // its lines (KoflCraft's FE-06)
        Action::Resolve { .. } if f.kind == Kind::NarrowFace => Some(Level::Poor),
        // a gap or wall narrower than a cell, resolved: either open at
        // both ends (a flow passage) or at the smallest cell allowed
        Action::Resolve { size } => {
            let near_min = min_size.is_some_and(|m| size <= 1.5 * m);
            (f.size < f.cell || near_min).then_some(Level::Poor)
        }
    }
}

/// What the crate answered for a gap to cap, in words (design section
/// 5).
pub fn not_capped_text(why: &NotCapped) -> String {
    match why {
        NotCapped::NotFound => "the gap's walls were not found at its place".into(),
        NotCapped::Open => "it is open at both ends, so it is no dead end".into(),
        NotCapped::Border { loops } => {
            format!("its mouth has {loops} borders; a cap needs one or two")
        }
        NotCapped::Channel { distance } => {
            format!("the mouth is too wide for a cap ({distance:.4} across)")
        }
        NotCapped::TooLarge { points } => {
            format!("the mouth has {points} points, too many to fill")
        }
        NotCapped::Fold => "the cap would fold: its walls end at different depths".into(),
    }
}

/// The cap of one gap as the view draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct CapShape {
    /// The small feature it caps.
    pub number: usize,
    /// The cap's triangles, the parts of the split triangles that stay,
    /// each with the input triangle it is a part of, and the triangles
    /// the cap removes (drawn as a ghost outline).
    pub cap: Vec<[[f64; 3]; 3]>,
    pub kept: Vec<([[f64; 3]; 3], u32)>,
    pub removed: Vec<[[f64; 3]; 3]>,
    pub cap_area: f64,
    pub removed_area: f64,
    pub width: f64,
}

/// The caps of the gaps whose action is `cap`, from the crate: those
/// capped, those it could not cap (number and why), and the input
/// triangles the caps replace (hidden while the preview shows).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapPreview {
    pub caps: Vec<CapShape>,
    pub refused: Vec<(usize, String)>,
    pub replaced: Vec<u32>,
}

/// The cap preview of the stored small features on `surface`: the
/// crate's `cap_gaps` with every gap whose action is `cap`, then
/// `apply_caps` (a cap that would change a triangle an earlier cap took
/// is left out, as KoflCraft does).
pub fn cap_preview(surface: &Surface, small: &[StoredSmall]) -> CapPreview {
    let gaps: Vec<&StoredSmall> = small
        .iter()
        .filter(|s| s.feature.action == Action::Cap)
        .collect();
    let mut out = CapPreview::default();
    if gaps.is_empty() {
        return out;
    }
    let places: Vec<([f64; 3], f64)> = gaps
        .iter()
        .map(|s| (s.feature.location, s.feature.size))
        .collect();
    let capping = match mesh_features::cap_gaps(surface, &places, &CapOptions::default()) {
        Ok(c) => c,
        Err(e) => {
            out.refused = gaps
                .iter()
                .map(|s| (s.number, format!("the surface cannot be capped ({e})")))
                .collect();
            return out;
        }
    };
    let capped = mesh_features::apply_caps(&capping);
    let fine = &capping.surface;
    let corner = |t: [u32; 3], pts: &[[f64; 3]]| t.map(|p| pts[p as usize]);
    // the caps apply_caps took, and the triangles of the refined surface
    // they removed
    let mut taken = vec![false; fine.triangles.len()];
    let mut applied = vec![false; gaps.len()];
    for (k, c) in capping.caps.iter().enumerate() {
        let Ok(c) = c else { continue };
        if c.removed.iter().any(|&t| taken[t as usize]) {
            continue;
        }
        for &t in &c.removed {
            taken[t as usize] = true;
        }
        applied[k] = true;
    }
    let mut replaced: Vec<u32> = Vec::new();
    for (k, (s, c)) in gaps.iter().zip(&capping.caps).enumerate() {
        match c {
            Err(why) => out.refused.push((s.number, not_capped_text(why))),
            Ok(_) if !applied[k] => out
                .refused
                .push((s.number, "another cap takes the same triangles".to_string())),
            Ok(c) => {
                let mut shape = CapShape {
                    number: s.number,
                    cap: Vec::new(),
                    kept: Vec::new(),
                    removed: c
                        .removed
                        .iter()
                        .map(|&t| corner(fine.triangles[t as usize], &fine.points))
                        .collect(),
                    cap_area: c.added_area,
                    removed_area: c.removed_area,
                    width: c.width,
                };
                replaced.extend(c.removed.iter().map(|&t| capping.parent[t as usize]));
                for (i, tri) in capped.triangles.iter().enumerate() {
                    if capped.cap_of[i] == k as u32 {
                        shape.cap.push(corner(*tri, &capped.points));
                    }
                }
                out.caps.push(shape);
            }
        }
    }
    replaced.sort_unstable();
    replaced.dedup();
    // what stays of the input triangles the caps split: every triangle
    // of the capped surface from a replaced input triangle
    for (i, tri) in capped.triangles.iter().enumerate() {
        let o = capped.origin[i];
        if o != mesh_features::NONE && replaced.binary_search(&o).is_ok() {
            // the shape of the first cap is enough to carry them
            if let Some(first) = out.caps.first_mut() {
                first.kept.push((corner(*tri, &capped.points), o));
            }
        }
    }
    out.replaced = replaced;
    out
}

/// The zones of the stored lines `f`, with the cap preview's answers:
/// red first, then yellow, then decided; within a level by size
/// against the cell, smallest first.
pub fn listing(
    f: Option<&FeatureLines>,
    preview: Option<&CapPreview>,
) -> Result<Value, murmel_mesh::MeshError> {
    let small = small_of(f)?;
    let settings: Settings = settings_of(f)?;
    let min = settings.min_size;
    let mut zones: Vec<(Level, f64, Value)> = Vec::new();
    for s in &small {
        let Some(level) = level_of(s, min) else {
            continue;
        };
        let feat = &s.feature;
        let ratio = feat.size / feat.cell.max(1e-300);
        let mut v = crate::features::small_value(s);
        v["level"] = json!(level.key());
        v["why"] = json!(why(s, min));
        v["options"] = options(s, min, preview);
        if feat.action == Action::Cap
            && let Some(p) = preview
        {
            if let Some(c) = p.caps.iter().find(|c| c.number == s.number) {
                v["cap"] = json!({
                    "cap_area": c.cap_area,
                    "removed_area": c.removed_area,
                    "width": c.width,
                    "triangles": c.cap.len(),
                });
            } else if let Some((_, w)) = p.refused.iter().find(|(n, _)| *n == s.number) {
                v["cap_refused"] = json!(w);
            }
        }
        zones.push((level, ratio, v));
    }
    zones.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let count = |l: Level| zones.iter().filter(|z| z.0 == l).count();
    Ok(json!({
        "summary": {
            "zones": zones.len(),
            "stop": count(Level::Stop),
            "poor": count(Level::Poor),
            "decided": count(Level::Decided),
        },
        "cell_size": settings.cell_size,
        "min_size": min,
        "zones": zones.into_iter().map(|z| z.2).collect::<Vec<_>>(),
    }))
}

/// One line of why a feature is a zone, in words.
fn why(s: &StoredSmall, min: Option<f64>) -> String {
    let f = &s.feature;
    let fmt = |x: f64| format!("{x:.4}");
    match f.action {
        Action::Stop => format!(
            "thinner than {} cells of the min size {}: the mesh stops here; cells of {} would resolve it{}",
            GAP_CELLS,
            min.map_or("?".into(), fmt),
            fmt(f.size / GAP_CELLS),
            if s.fix_in_cad {
                " (marked: close it in the CAD)"
            } else {
                ""
            }
        ),
        Action::Cap => format!(
            "a dead end narrower than one cell ({}): closed at its mouth by a flat wall before meshing",
            fmt(f.cell)
        ),
        Action::Relax => "let go by hand: the mesh goes over it".into(),
        Action::Resolve { size } if f.kind == Kind::NarrowFace => format!(
            "a ring narrower than a cell: cells of its width {}, the wall layers thin to 5 % of it at its lines",
            fmt(size)
        ),
        Action::Resolve { size } => format!(
            "narrower than one cell ({}): resolved with cells of {}; layer stacks end here",
            fmt(f.cell),
            fmt(size)
        ),
    }
}

/// The options of a zone: each with whether it can be taken now and, if
/// not, why.
fn options(s: &StoredSmall, min: Option<f64>, preview: Option<&CapPreview>) -> Value {
    let f = &s.feature;
    let gap = f.kind == Kind::ThinGap;
    let refused = preview.and_then(|p| p.refused.iter().find(|(n, _)| *n == s.number));
    let mut out = serde_json::Map::new();
    let mut put = |c: Choice, ok: bool, note: Option<String>| {
        let mut v = json!({ "available": ok });
        if let Some(n) = note {
            v["note"] = json!(n);
        }
        out.insert(c.key().into(), v);
    };
    put(
        Choice::Cap,
        gap && f.action == Action::Cap && refused.is_none(),
        Some(if !gap {
            "only a thin gap can be capped".into()
        } else if f.action == Action::Cap {
            refused.map_or("capped at its mouth (preview)".into(), |r| r.1.clone())
        } else {
            "the crate caps only dead-end gaps narrower than one cell".into()
        }),
    );
    put(
        Choice::Resolve,
        false,
        Some(format!(
            "cells of {:.4} resolve it; a size set by hand arrives when kofl mesh reads it from the file",
            f.size
                / if gap || f.kind == Kind::ThinWall {
                    GAP_CELLS
                } else {
                    1.0
                }
        )),
    );
    put(Choice::Relax, f.action != Action::Relax, None);
    let wanted = f.size / GAP_CELLS;
    put(
        Choice::SmallerCells,
        f.action == Action::Stop,
        Some(format!(
            "min size {:.4} for the whole surface (now {}); set the same in kofl mesh (advanced.thickness.min_size)",
            0.999 * wanted,
            min.map_or("?".into(), |m| format!("{m:.4}"))
        )),
    );
    put(
        Choice::Cad,
        f.action == Action::Stop && !s.fix_in_cad,
        Some(if s.fix_in_cad {
            "marked: listed in the CAD to-do list prepare.save writes beside the surface file"
                .into()
        } else {
            "the mesh still stops here; prepare.save lists it in the CAD to-do list beside the surface file".into()
        }),
    );
    put(Choice::Auto, s.by_hand, None);
    Value::Object(out)
}

/// The problem zones as the view draws them: per facet of the surface
/// its level (0 none, 1 stop, 2 poor, 3 decided), the facets the caps
/// replace, and the caps. Synced by `Session::redraw`; not an undo step.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneDraw {
    /// The switch "Problem zones" (on by default).
    pub shown: bool,
    /// The lines the paint was made for (compared by pointer).
    pub lines: Option<Arc<FeatureLines>>,
    pub paint: Option<Arc<ZonePaint>>,
}

impl Default for ZoneDraw {
    fn default() -> Self {
        ZoneDraw {
            shown: true,
            lines: None,
            paint: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZonePaint {
    pub facet: Vec<u8>,
    pub preview: CapPreview,
}

impl ZoneDraw {
    /// The level of facet `f` (0 none) while the zones show.
    pub fn facet_level(&self, f: usize) -> u8 {
        match &self.paint {
            Some(p) if self.shown => p.facet.get(f).copied().unwrap_or(0),
            _ => 0,
        }
    }

    /// Whether a cap replaces facet `f` while the zones show.
    pub fn replaced(&self, f: usize) -> bool {
        match &self.paint {
            Some(p) if self.shown => p.preview.replaced.binary_search(&(f as u32)).is_ok(),
            _ => false,
        }
    }
}

/// The facets of each zone: around the zone's place (within one and a
/// half of its size, at least the triangle it lies on), until the crate
/// lists the triangles of a feature (design section 10); a resolved ring
/// takes the facets between its lines.
fn paint(surface: &Surface, f: &FeatureLines, small: &[StoredSmall], min: Option<f64>) -> Vec<u8> {
    let n = surface.triangles.len();
    let mut facet = vec![0u8; n];
    let centroid = |t: usize| {
        let tri = surface.triangles[t];
        let mut c = [0.0; 3];
        for p in tri {
            for k in 0..3 {
                c[k] += surface.points[p as usize][k] / 3.0;
            }
        }
        c
    };
    let dist = |a: [f64; 3], b: [f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    // edges on a stored line bound a ring
    let mut on_line = std::collections::HashSet::new();
    for line in &f.lines {
        for w in line.windows(2) {
            on_line.insert((w[0].min(w[1]), w[0].max(w[1])));
        }
    }
    let mut by_edge: std::collections::HashMap<(u32, u32), Vec<usize>> = Default::default();
    for (t, tri) in surface.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(t);
        }
    }
    let code = |l: Level| match l {
        Level::Stop => 1u8,
        Level::Poor => 2,
        Level::Decided => 3,
    };
    for s in small {
        let Some(level) = level_of(s, min) else {
            continue;
        };
        let feat = &s.feature;
        let mark = |t: usize, facet: &mut Vec<u8>| {
            // the stronger level wins (stop over poor over decided)
            let c = code(level);
            if facet[t] == 0 || c < facet[t] {
                facet[t] = c;
            }
        };
        let nearest = (0..n).min_by(|&a, &b| {
            dist(centroid(a), feat.location).total_cmp(&dist(centroid(b), feat.location))
        });
        let Some(seed) = nearest else { continue };
        if feat.kind == Kind::NarrowFace {
            // the face between the lines: grown from the triangle at its
            // place across edges on no stored line
            let mut seen = vec![false; n];
            let mut stack = vec![seed];
            seen[seed] = true;
            while let Some(t) = stack.pop() {
                mark(t, &mut facet);
                let tri = surface.triangles[t];
                for k in 0..3 {
                    let e = (tri[k].min(tri[(k + 1) % 3]), tri[k].max(tri[(k + 1) % 3]));
                    if on_line.contains(&e) {
                        continue;
                    }
                    for &u in by_edge.get(&e).into_iter().flatten() {
                        if !seen[u] {
                            seen[u] = true;
                            stack.push(u);
                        }
                    }
                }
            }
        } else {
            let r = 1.5 * feat.size;
            mark(seed, &mut facet);
            for t in 0..n {
                let tri = surface.triangles[t];
                if tri
                    .iter()
                    .any(|&p| dist(surface.points[p as usize], feat.location) <= r)
                {
                    mark(t, &mut facet);
                }
            }
        }
    }
    facet
}

/// Whether the zone paint of `d` is out of date with the lines it draws.
pub(crate) fn stale(d: &crate::Display) -> bool {
    match (&d.edge_lines.lines, &d.zones.lines) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    }
}

/// Whether the lines `d` draws list small features (the zones need the
/// crate's surface then).
pub(crate) fn wanted(d: &crate::Display) -> bool {
    d.edge_lines
        .lines
        .as_ref()
        .is_some_and(|f| !f.small_features.is_empty())
}

/// Bring the zone paint of `d` up to date with the lines it draws: made
/// again when the lines change (the cap preview with them), dropped
/// without lines. `surface` is the crate's surface of the model (with
/// `facets` facets), needed only when [`stale`] and [`wanted`].
pub(crate) fn ensure(d: &mut crate::Display, surface: Option<&Arc<Surface>>, facets: usize) {
    if !stale(d) {
        return;
    }
    let lines = d.edge_lines.lines.clone();
    d.zones.lines = lines.clone();
    d.zones.paint = None;
    let (Some(f), Some(surface)) = (lines, surface) else {
        return;
    };
    if f.small_features.is_empty() || surface.triangles.len() != facets {
        return;
    }
    let (Ok(small), Ok(settings)) = (small_of(Some(&f)), settings_of(Some(&f))) else {
        return;
    };
    let preview = cap_preview(surface, &small);
    let facet = paint(surface, &f, &small, settings.min_size);
    d.zones.paint = Some(Arc::new(ZonePaint { facet, preview }));
}

/// The cap preview's triangles, appended to the mesh's own faces of `s`
/// (they stand in for the facets the caps replace): the parts of the
/// split facets in their facet's colour, the caps in `zone_cap`.
pub(crate) fn append_faces(
    s: &mut crate::surface::Surface,
    mesh: &murmel_mesh::Mesh,
    tokens: &crate::theme::Tokens,
    display: &crate::Display,
) {
    let draw = &display.zones;
    let Some(p) = draw.paint.as_ref().filter(|_| draw.shown) else {
        return;
    };
    if p.preview.caps.is_empty() || !display.mesh_faces() {
        return;
    }
    let o = s.origin;
    let cap = tokens.mesh.field.zone_cap.linear();
    let mut push = |tri: [[f64; 3]; 3], c: [f32; 3]| {
        let q = tri.map(|v| [0, 1, 2].map(|k| (v[k] - o[k]) as f32));
        let (a, b) = (
            [0, 1, 2].map(|k| q[1][k] - q[0][k]),
            [0, 1, 2].map(|k| q[2][k] - q[0][k]),
        );
        let mut nrm = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let len = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
        if len > 0.0 {
            nrm = nrm.map(|x| x / len);
        }
        let base = s.positions.len() as u32;
        for v in q {
            s.positions.push(v);
            s.normals.push(nrm);
            s.colors.push(c);
            s.values.push([0.0; 4]);
        }
        s.indices.extend([base, base + 1, base + 2]);
        s.tri_cell.push(murmel_mesh::NO_CELL);
        s.tri_face.push(murmel_mesh::NO_CELL);
    };
    for shape in &p.preview.caps {
        for &(tri, from) in &shape.kept {
            let c = display.face_color(mesh, tokens, from as usize).linear();
            push(tri, c);
        }
        for &tri in &shape.cap {
            push(tri, cap);
        }
    }
}

/// The outline of what each cap removes, drawn as thin lines in
/// `zone_ghost` with the lines that hide behind faces.
pub(crate) fn append_ghost(
    s: &mut crate::surface::Surface,
    tokens: &crate::theme::Tokens,
    display: &crate::Display,
) {
    let draw = &display.zones;
    let Some(p) = draw.paint.as_ref().filter(|_| draw.shown) else {
        return;
    };
    let o = s.origin;
    let c = tokens.mesh.field.zone_ghost.linear();
    for shape in &p.preview.caps {
        for tri in &shape.removed {
            let q = tri.map(|v| [0, 1, 2].map(|k| (v[k] - o[k]) as f32));
            for k in 0..3 {
                s.stream_positions.extend([q[k], q[(k + 1) % 3]]);
                s.stream_colors.extend([c, c]);
            }
        }
    }
}

/// The level of a zone of the stored small feature `number`, for the
/// tools (`None` when it is no zone).
pub fn zone_of(f: Option<&FeatureLines>, number: usize) -> Option<(StoredSmall, Option<Level>)> {
    let small = small_of(f).ok()?;
    let min = settings_of(f).ok()?.min_size;
    let s = small.into_iter().find(|s| s.number == number)?;
    let level = level_of(&s, min);
    Some((s, level))
}

/// `kind_key` for the help text of a zone.
pub fn zone_kind(s: &StoredSmall) -> &'static str {
    kind_key(s.feature.kind)
}

// ---- the session -------------------------------------------------------------

/// What `zone.set` did.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZoneDone {
    pub number: usize,
    pub option: Choice,
    /// The tool that made the edit (an undo step of prepare.undo under
    /// that name).
    pub tool: &'static str,
    /// For `smaller_cells`: the new min size of the surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_size: Option<f64>,
}

fn err(code: &'static str, message: impl Into<String>) -> murmel_mesh::MeshError {
    murmel_mesh::MeshError::new(code, message.into())
}

impl crate::Session {
    /// The problem zones of the open surface model (`zone.list`).
    pub fn zone_listing(&mut self) -> Result<Value, murmel_mesh::MeshError> {
        let (e, surface) = self.lines_parts()?;
        let f = e.table.features.clone();
        let paint =
            self.display
                .zones
                .paint
                .clone()
                .filter(|_| match (&f, &self.display.zones.lines) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    _ => false,
                });
        let preview = match paint {
            Some(p) => p.preview.clone(),
            None => {
                let small = small_of(f.as_deref())?;
                cap_preview(&surface, &small)
            }
        };
        let mut v = listing(f.as_deref(), Some(&preview))?;
        v["shown"] = json!(self.display.zones.shown);
        Ok(v)
    }

    /// Take option `choice` for the zone of small feature `number`
    /// (`zone.set`), as one undo step of the panel's history.
    pub fn zone_set(
        &mut self,
        number: usize,
        choice: Choice,
    ) -> Result<ZoneDone, murmel_mesh::MeshError> {
        let (e, _) = self.lines_parts()?;
        let f = e.table.features.clone();
        let Some((s, _)) = zone_of(f.as_deref(), number) else {
            return Err(err(
                "PREP010",
                format!("there is no small feature {number}; zone.list gives the zones"),
            ));
        };
        let done = |tool, min_size| ZoneDone {
            number,
            option: choice,
            tool,
            min_size,
        };
        match choice {
            Choice::Relax => {
                self.feature_small(&[number], true)?;
                Ok(done("feature.small", None))
            }
            Choice::Auto => {
                self.feature_small(&[number], false)?;
                Ok(done("feature.small", None))
            }
            Choice::Cap => {
                if s.feature.kind != Kind::ThinGap {
                    return Err(err("PREP009", "only a thin gap can be capped"));
                }
                if s.feature.action == Action::Cap {
                    return Ok(done("feature.small", None));
                }
                // the rule caps every dead-end gap narrower than a cell:
                // back to the rule, then see whether it caps this one
                self.feature_small(&[number], false)?;
                let (e, _) = self.lines_parts()?;
                let f = e.table.features.clone();
                let capped = small_of(f.as_deref())?.iter().any(|t| {
                    t.feature.kind == Kind::ThinGap
                        && t.feature.action == Action::Cap
                        && dist(t.feature.location, s.feature.location) <= s.feature.size
                });
                if capped {
                    Ok(done("feature.small", None))
                } else {
                    Err(err(
                        "PREP009",
                        "the crate does not cap this gap: it caps only dead-end gaps narrower than one cell; the gap was handed back to the rule",
                    ))
                }
            }
            Choice::SmallerCells => {
                if s.feature.action != Action::Stop {
                    return Err(err(
                        "PREP009",
                        "smaller cells are offered for a gap that stops the mesh",
                    ));
                }
                let min = 0.999 * s.feature.size / GAP_CELLS;
                self.edge_propose(None, Some(min), None)?;
                Ok(done("edge.propose", Some(min)))
            }
            Choice::Resolve => Err(err(
                "PREP009",
                format!(
                    "a cell size set by hand arrives when kofl mesh reads it from the surface file; cells of {:.4} would resolve it (smaller_cells sets the min size)",
                    s.feature.size / GAP_CELLS
                ),
            )),
            Choice::Cad => {
                if s.feature.action != Action::Stop {
                    return Err(err(
                        "PREP009",
                        "close it in the CAD is offered for a place that stops the mesh",
                    ));
                }
                let (e, _) = self.lines_parts()?;
                let Some(f) = e.table.features.clone() else {
                    return Err(err("PREP007", "the surface lists no small features"));
                };
                let f = crate::features::set_cad(&f, &[number], true)?;
                e.commit_lines("zone.set", f);
                self.redraw();
                Ok(done("zone.set", None))
            }
        }
    }

    /// The switch "Problem zones" (`zone.show`).
    pub fn zone_show(&mut self, on: bool) {
        self.display.zones.shown = on;
        self.redraw();
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
