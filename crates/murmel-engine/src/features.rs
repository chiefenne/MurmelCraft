//! Feature lines of a surface prepared for meshing: the Edges and Small
//! features steps of Prepare for meshing (requirements PM-02 to PM-09,
//! `docs/prepare-for-meshing.md`). Detection, the keep or relax proposal
//! and the small-feature finder are KoflCraft's shared crate
//! `mesh-features` (PM-07); this module is the file around them, and it
//! does what KoflCraft's `mesh-engine/src/features.rs` does, step for
//! step, so both programs write the same surface file 1.1 from the same
//! surface (the contract is KoflCraft's `docs/feature-lines.md`):
//!
//! - patch ids go into the detection, so borders between patches are
//!   lines;
//! - the proposal uses one cell size the engineer gives (`cell_size`),
//!   `min_size` a sixth of it unless given;
//! - lines with reason 1 or 2 (borders) are always kept and cannot be
//!   relaxed;
//! - a mark by hand is origin 1 with class 1 or 2 and reason 4 or 20;
//!   after a mark the proposal runs again with the hand marks, so line
//!   numbers can change;
//! - an action set by hand on a small feature (`by_hand`, relax) goes to
//!   the feature of the same kind at the same place after a new
//!   proposal; `auto` takes the hand mark away and proposes again.
//!
//! The lines live in the patch editor's table ([`crate::patches::Table`]),
//! so patch edits, line marks and small-feature actions share one undo
//! history (the maintainer's card 7 of 2026-12-10).

use std::sync::Arc;

pub use mesh_features::DetectOptions as Angles;
use mesh_features::{
    Action, CellSize, Class, DetectOptions, Kind, ProposeOptions, Reason, SmallFeature,
    SmallOptions, Surface,
};
use murmel_mesh::surface_file::FeatureLines;
use murmel_mesh::{Mesh, MeshError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::patches::Editor;

/// Cells across a thin gap (KoflCraft's FE-06, PM-09).
pub const GAP_CELLS: f64 = 3.0;

/// The detection angle a slider starts at: the crate's strong angle.
pub const DETECT_DEG: f64 = 40.0;

/// The detection slider's range, degrees (design section 5).
pub const MIN_DETECT_DEG: f64 = 10.0;
pub const MAX_DETECT_DEG: f64 = 90.0;

/// The values of the Edges step kept as your defaults
/// (`[defaults.prepare]`, [`crate::defaults::Kind::Prepare`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrepareSettings {
    /// The angle the detection slider starts at.
    pub detect_angle_deg: f64,
}

impl Default for PrepareSettings {
    fn default() -> Self {
        PrepareSettings {
            detect_angle_deg: DETECT_DEG,
        }
    }
}

impl PrepareSettings {
    /// The settings your defaults give.
    pub fn from_defaults(d: &crate::defaults::Defaults) -> PrepareSettings {
        let mut p = PrepareSettings::default();
        if let Some(v) = d
            .get(crate::defaults::Kind::Prepare, "detect_angle_deg")
            .and_then(|v| v.as_f64())
        {
            p.detect_angle_deg = v;
        }
        p
    }
}

fn err(code: &'static str, message: impl Into<String>) -> MeshError {
    MeshError::new(code, message.into())
}

/// The settings a surface was prepared with (`feature_settings`), in
/// KoflCraft's JSON.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub detect: DetectOptions,
    pub propose: ProposeOptions,
    /// The cell size the proposal compared lines and faces with; `None`
    /// while the lines are only detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell_size: Option<f64>,
    /// The smallest cell size allowed in thin gaps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_size: Option<f64>,
}

/// A small feature as stored (`small_features`): the finder's entry and
/// whether a person set its action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredSmall {
    pub number: usize,
    #[serde(flatten)]
    pub feature: SmallFeature,
    #[serde(default)]
    pub by_hand: bool,
    /// Marked to be closed in the CAD (MurmelCraft's zone option, the
    /// maintainer's card of 2026-12-11): the run still stops there, and
    /// prepare.save lists it in the CAD to-do list. Written only when
    /// set, so KoflCraft's files and ours stay the same otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fix_in_cad: bool,
}

/// The surface of `mesh` as the crate takes it: triangles only, no edge
/// with more than two facets (PREP004).
pub fn surface_of(mesh: &Mesh) -> Result<Surface, MeshError> {
    let b = &mesh.boundary;
    let mut triangles = Vec::with_capacity(b.len());
    for f in 0..b.len() {
        let nodes = b.get(f);
        let [a, c, d] = nodes else {
            return Err(err(
                "PREP004",
                format!(
                    "facet {f} has {} points; feature lines need a surface of triangles",
                    nodes.len()
                ),
            ));
        };
        triangles.push([*a, *c, *d]);
    }
    Surface::new(mesh.points.clone(), triangles).map_err(|e| {
        err(
            "PREP004",
            format!("the surface cannot carry feature lines: {e}"),
        )
    })
}

/// The settings stored in `f`, or the defaults (PREP008 when they
/// cannot be read).
pub fn settings_of(f: Option<&FeatureLines>) -> Result<Settings, MeshError> {
    match f.map(|f| f.settings.as_str()) {
        None | Some("") => Ok(Settings::default()),
        Some(text) => serde_json::from_str(text).map_err(|e| {
            err(
                "PREP008",
                format!("the feature settings of the surface cannot be read ({e}); run edge.detect again"),
            )
        }),
    }
}

/// The small features stored in `f` (PREP008 when they cannot be read).
pub fn small_of(f: Option<&FeatureLines>) -> Result<Vec<StoredSmall>, MeshError> {
    match f.map(|f| f.small_features.as_str()) {
        None | Some("") => Ok(Vec::new()),
        Some(text) => serde_json::from_str(text).map_err(|e| {
            err(
                "PREP008",
                format!(
                    "the small features of the surface cannot be read ({e}); run edge.propose again"
                ),
            )
        }),
    }
}

fn json_text<T: Serialize>(v: &T) -> Result<String, MeshError> {
    serde_json::to_string(v).map_err(|e| err("PREP008", e.to_string()))
}

fn class_of(code: i8) -> Class {
    match code {
        1 => Class::Keep,
        2 => Class::Relax,
        _ => Class::Unmarked,
    }
}

/// The marks by hand of `f`, per edge of `surface` (PM-06).
fn by_hand(f: Option<&FeatureLines>, surface: &Surface) -> Vec<Class> {
    let Some(f) = f else {
        return vec![Class::Unmarked; surface.edges.len()];
    };
    let marks: Vec<(&[u32], Class)> = f
        .lines
        .iter()
        .zip(&f.class)
        .zip(&f.origin)
        .filter(|(_, o)| **o == 1)
        .map(|((points, class), _)| (points.as_slice(), class_of(*class)))
        .collect();
    mesh_features::hand_marks(surface, &marks)
}

fn patch_ids(facet_patch: &[u32]) -> Vec<i32> {
    facet_patch.iter().map(|&p| p as i32).collect()
}

/// Detect the lines and store them unmarked; marks set by hand stay on
/// their edges (PM-06). The classes of an earlier proposal and its small
/// features are dropped: propose again.
pub fn detect_lines(
    surface: &Surface,
    facet_patch: &[u32],
    old: Option<&FeatureLines>,
    options: DetectOptions,
) -> Result<FeatureLines, MeshError> {
    let hand = by_hand(old, surface);
    let detection = mesh_features::detect(surface, &options, Some(&patch_ids(facet_patch)));
    let mut stored = FeatureLines::default();
    for line in &detection.lines {
        // a line under one hand mark keeps it
        let mark =
            line.edges.first().map(|&e| hand[e as usize]).filter(|&m| {
                m != Class::Unmarked && line.edges.iter().all(|&e| hand[e as usize] == m)
            });
        stored.lines.push(line.points.clone());
        let (class, origin, reason) = match mark {
            Some(Class::Keep) => (1, 1, Reason::KeptByHand.code()),
            Some(_) => (2, 1, Reason::RelaxedByHand.code()),
            None => (0, 0, 0),
        };
        stored.class.push(class);
        stored.origin.push(origin);
        stored.reason.push(reason);
    }
    let mut settings = settings_of(old)?;
    settings.detect = options;
    stored.settings = json_text(&settings)?;
    Ok(stored)
}

/// Propose keep or relax for every line and list the small features,
/// with the stored settings (PM-08, PM-09); `cell_size`, `min_size` and
/// `detect` replace the stored ones. Marks and small-feature actions set
/// by hand stay.
pub fn propose_lines(
    surface: &Surface,
    facet_patch: &[u32],
    old: Option<&FeatureLines>,
    cell_size: Option<f64>,
    min_size: Option<f64>,
    detect: Option<DetectOptions>,
) -> Result<FeatureLines, MeshError> {
    let mut settings = settings_of(old)?;
    if let Some(d) = detect {
        settings.detect = d;
    }
    let cell = cell_size.or(settings.cell_size).ok_or_else(|| {
        err(
            "PREP005",
            "the proposal needs the cell size the mesh will have: give cell_size",
        )
    })?;
    if !(cell.is_finite() && cell > 0.0) {
        return Err(err("PREP005", "cell_size must be a positive number"));
    }
    let min = min_size.or(settings.min_size).unwrap_or(cell / 6.0);
    if !(min.is_finite() && min > 0.0 && min <= cell) {
        return Err(err(
            "PREP005",
            "min_size must be positive and not larger than cell_size",
        ));
    }
    settings.cell_size = Some(cell);
    settings.min_size = Some(min);
    // a narrow ring the smallest cell can resolve keeps its lines (as
    // KoflCraft's features.rs, its FE-06)
    settings.propose.resolve_rings = Some(min);
    let hand = by_hand(old, surface);
    let before = small_of(old)?;
    let detection = mesh_features::detect(surface, &settings.detect, Some(&patch_ids(facet_patch)));
    let size = CellSize::Uniform(cell);
    let proposal =
        mesh_features::propose(surface, &detection, size, Some(&hand), &settings.propose);
    let found = mesh_features::small_features(
        surface,
        &proposal,
        size,
        &SmallOptions {
            gap_cells: GAP_CELLS,
            min_size: min,
            ..Default::default()
        },
    );
    // an action set by hand stays on the feature of the same kind at the
    // same place
    let small: Vec<StoredSmall> = found
        .into_iter()
        .enumerate()
        .map(|(number, feature)| {
            let old = before.iter().find(|o| {
                o.by_hand
                    && o.feature.kind == feature.kind
                    && distance(o.feature.location, feature.location)
                        <= feature.size.max(feature.cell)
            });
            match old {
                Some(o) => StoredSmall {
                    number,
                    feature: SmallFeature {
                        action: o.feature.action,
                        ..feature
                    },
                    by_hand: true,
                    fix_in_cad: o.fix_in_cad,
                },
                None => StoredSmall {
                    number,
                    feature,
                    by_hand: false,
                    fix_in_cad: false,
                },
            }
        })
        .collect();
    let mut stored = FeatureLines::default();
    for (line, mark) in proposal.lines.iter().zip(&proposal.marks) {
        stored.lines.push(line.points.clone());
        stored.class.push(mark.class as i8);
        stored.origin.push(i8::from(matches!(
            mark.reason,
            Reason::KeptByHand | Reason::RelaxedByHand
        )));
        stored.reason.push(mark.reason.code());
    }
    stored.settings = json_text(&settings)?;
    stored.small_features = json_text(&small)?;
    Ok(stored)
}

/// The lines of `f` found again for new patches: proposed again when a
/// proposal ran, else detected again (a patch edit; KoflCraft does the
/// same when it runs its tools on the new patches).
pub fn again(
    surface: &Surface,
    facet_patch: &[u32],
    f: &FeatureLines,
) -> Result<FeatureLines, MeshError> {
    let settings = settings_of(Some(f))?;
    if settings.cell_size.is_some() {
        propose_lines(surface, facet_patch, Some(f), None, None, None)
    } else {
        detect_lines(surface, facet_patch, Some(f), settings.detect)
    }
}

/// The lines of `f`, found on `old`, found again on `new`: the same CAD
/// model cut at another resolution. A mark set by hand goes to the line
/// at the same place, `near` apart at most, and an action of a small
/// feature to the feature there. The new lines, and how many marks by
/// hand found no line.
pub(crate) fn on_other_facets(
    old: &[[f64; 3]],
    new: &Surface,
    facet_patch: &[u32],
    f: &FeatureLines,
    near: f64,
) -> Result<(FeatureLines, usize), MeshError> {
    let bare = FeatureLines {
        settings: f.settings.clone(),
        ..Default::default()
    };
    let mut found = again(new, facet_patch, &bare)?;
    let place = |points: &[[f64; 3]], line: &[u32]| -> Vec<[f64; 3]> {
        line.iter().map(|&p| points[p as usize]).collect()
    };
    let lines: Vec<Vec<[f64; 3]>> = found.lines.iter().map(|l| place(&new.points, l)).collect();
    let mut lost = 0;
    for k in (0..f.lines.len()).filter(|&k| f.origin[k] == 1) {
        let was = place(old, &f.lines[k]);
        let mut any = false;
        for (n, line) in lines.iter().enumerate() {
            if lies_on(line, &was, near) {
                found.class[n] = f.class[k];
                found.origin[n] = 1;
                found.reason[n] = f.reason[k];
                any = true;
            }
        }
        lost += usize::from(!any);
    }
    found.small_features = f.small_features.clone();
    Ok((again(new, facet_patch, &found)?, lost))
}

/// Whether every point of the polyline `a` is within `near` of `b`.
fn lies_on(a: &[[f64; 3]], b: &[[f64; 3]], near: f64) -> bool {
    a.iter().all(|&p| {
        b.windows(2).any(|s| {
            let d = [0, 1, 2].map(|k| s[1][k] - s[0][k]);
            let w = [0, 1, 2].map(|k| p[k] - s[0][k]);
            let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let dw = d[0] * w[0] + d[1] * w[1] + d[2] * w[2];
            let t = if dd > 0.0 {
                (dw / dd).clamp(0.0, 1.0)
            } else {
                0.0
            };
            distance(p, [0, 1, 2].map(|k| s[0][k] + t * d[k])) <= near
        })
    })
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Which lines a mark by hand goes to (`edge.set`, as KoflCraft's).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    /// Line numbers, as `edge.list` shows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<usize>,
    /// All lines that lie wholly in this box (`min`, `max`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<[[f64; 3]; 2]>,
    /// All lines with this reason code (as `edge.list` shows it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<i16>,
}

/// The class a mark by hand sets: `auto` hands the line back to the
/// proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetClass {
    Keep,
    Relax,
    Auto,
}

/// Mark the selected lines of `f` by hand and, when a proposal ran, run
/// it again so the lines that depend on them follow (PM-06). Returns the
/// new lines and the numbers of the lines marked, as they were before.
pub fn set_lines(
    surface: &Surface,
    facet_patch: &[u32],
    f: &FeatureLines,
    selection: &Selection,
    class: SetClass,
) -> Result<(FeatureLines, Vec<usize>), MeshError> {
    if f.lines.is_empty() {
        return Err(err(
            "PREP003",
            "the surface has no feature lines yet: run edge.detect or edge.propose first",
        ));
    }
    if let Some(&n) = selection.lines.iter().find(|&&n| n >= f.lines.len()) {
        return Err(err(
            "PREP005",
            format!(
                "there is no line {n}; the surface has lines 0 to {}",
                f.lines.len() - 1
            ),
        ));
    }
    let points = &surface.points;
    let mut chosen: Vec<usize> = selection.lines.clone();
    for (n, line) in f.lines.iter().enumerate() {
        let in_box = selection.inside.is_some_and(|[lo, hi]| {
            line.iter().all(|&p| {
                (0..3).all(|k| points[p as usize][k] >= lo[k] && points[p as usize][k] <= hi[k])
            })
        });
        let with_reason = selection.reason.is_some_and(|r| f.reason[n] == r);
        let wanted = match (selection.inside.is_some(), selection.reason.is_some()) {
            (true, true) => in_box && with_reason,
            (true, false) => in_box,
            (false, true) => with_reason,
            (false, false) => false,
        };
        if wanted {
            chosen.push(n);
        }
    }
    chosen.sort_unstable();
    chosen.dedup();
    if chosen.is_empty() {
        return Err(err("PREP005", "the selection holds no line"));
    }
    let mut stored = f.clone();
    for &n in &chosen {
        // open borders and borders between patches are always kept (PM-02)
        let fixed = [Reason::Border.code(), Reason::PatchBorder.code()].contains(&stored.reason[n]);
        if fixed && class != SetClass::Keep {
            return Err(err(
                "PREP006",
                format!(
                    "line {n} is a border of the surface or between two patches and is always kept; merge the patches to give it up"
                ),
            ));
        }
        let (c, o, r) = match class {
            SetClass::Keep => (1, 1, Reason::KeptByHand.code()),
            SetClass::Relax => (2, 1, Reason::RelaxedByHand.code()),
            SetClass::Auto => (0, 0, 0),
        };
        stored.class[n] = c;
        stored.origin[n] = o;
        stored.reason[n] = r;
    }
    if settings_of(Some(&stored))?.cell_size.is_some() {
        stored = propose_lines(surface, facet_patch, Some(&stored), None, None, None)?;
    }
    Ok((stored, chosen))
}

/// Set the action of small features by hand: `relax` lets the mesh go
/// over them (a thin gap then no longer stops the run), else they go
/// back to the rule (PM-09).
pub fn set_small(
    surface: &Surface,
    facet_patch: &[u32],
    f: &FeatureLines,
    numbers: &[usize],
    relax: bool,
) -> Result<FeatureLines, MeshError> {
    let mut small = small_of(Some(f))?;
    if small.is_empty() {
        return Err(err(
            "PREP007",
            "the surface lists no small features: run edge.propose first",
        ));
    }
    if numbers.is_empty() {
        return Err(err("PREP005", "name the small features by their numbers"));
    }
    for &n in numbers {
        let last = small.len() - 1;
        let Some(entry) = small.get_mut(n) else {
            return Err(err(
                "PREP005",
                format!("there is no small feature {n}; the surface has 0 to {last}"),
            ));
        };
        entry.by_hand = relax;
        entry.fix_in_cad = false;
        if relax {
            entry.feature.action = Action::Relax;
        }
    }
    let mut stored = f.clone();
    stored.small_features = json_text(&small)?;
    // back to automatic takes the rule's action again
    if !relax {
        stored = propose_lines(surface, facet_patch, Some(&stored), None, None, None)?;
    }
    Ok(stored)
}

/// Mark small features to be closed in the CAD (`on`) or take the mark
/// away: the action stays (a gap that stops the mesh still stops it).
pub fn set_cad(f: &FeatureLines, numbers: &[usize], on: bool) -> Result<FeatureLines, MeshError> {
    let mut small = small_of(Some(f))?;
    for &n in numbers {
        let Some(entry) = small.get_mut(n) else {
            return Err(err("PREP005", format!("there is no small feature {n}")));
        };
        entry.fix_in_cad = on;
        entry.by_hand = on || entry.feature.action == Action::Relax && entry.by_hand;
    }
    let mut stored = f.clone();
    stored.small_features = json_text(&small)?;
    Ok(stored)
}

/// The CAD to-do list of the small features marked to be closed in the
/// CAD, as TOML (the maintainer's card of 2026-12-11), or `None` when
/// none is marked.
pub fn cad_todo(f: Option<&FeatureLines>, surface_name: &str) -> Result<Option<String>, MeshError> {
    let small = small_of(f)?;
    let marked: Vec<&StoredSmall> = small.iter().filter(|s| s.fix_in_cad).collect();
    if marked.is_empty() {
        return Ok(None);
    }
    let mut t = String::new();
    t.push_str("# Places to close in the CAD before KoflCraft meshes this surface.\n");
    t.push_str("# Written by MurmelCraft's Prepare for meshing (zone option\n");
    t.push_str("# \"Close it in the CAD\"); sizes in the units of the surface file.\n");
    t.push_str(&format!("surface = {}\n", toml_string(surface_name)));
    t.push_str(&format!("places = {}\n", marked.len()));
    for s in marked {
        let f = &s.feature;
        t.push_str("\n[[place]]\n");
        t.push_str(&format!("number = {}\n", s.number));
        t.push_str(&format!("kind = {}\n", toml_string(kind_name(f.kind))));
        t.push_str(&format!("size = {}\n", f.size));
        t.push_str(&format!("cell = {}\n", f.cell));
        t.push_str(&format!(
            "location = [{}, {}, {}]\n",
            f.location[0], f.location[1], f.location[2]
        ));
        let what = match f.action {
            Action::Stop => "stops the mesh",
            Action::Cap => "capped at its mouth",
            Action::Relax => "the mesh goes over it",
            Action::Resolve { .. } => "resolved with small cells",
        };
        t.push_str(&format!("now = {}\n", toml_string(what)));
    }
    Ok(Some(t))
}

/// A TOML basic string.
fn toml_string(v: &str) -> String {
    let mut out = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn class_name(code: i8) -> &'static str {
    match code {
        1 => "keep",
        2 => "relax",
        _ => "unmarked",
    }
}

const REASONS: [Reason; 11] = [
    Reason::Border,
    Reason::PatchBorder,
    Reason::Sharp,
    Reason::KeptByHand,
    Reason::Stub,
    Reason::Shallow,
    Reason::Short,
    Reason::FacetOfCurvedFace,
    Reason::NarrowFace,
    Reason::EndsInTheOpen,
    Reason::RelaxedByHand,
];

/// The reason of a code in the crate's words (English; the window
/// translates by code).
pub fn reason_text(code: i16) -> &'static str {
    REASONS
        .into_iter()
        .find(|r| r.code() == code)
        .map_or("not proposed yet", Reason::text)
}

/// The reason codes a file can hold, 0 included.
pub fn reason_codes() -> Vec<i16> {
    std::iter::once(0)
        .chain(REASONS.into_iter().map(Reason::code))
        .collect()
}

/// The kind in words, as KoflCraft lists it.
pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::ShortLine => "short line",
        Kind::LooseSharpLine => "sharp line with a loose end",
        Kind::NarrowFace => "narrow face",
        Kind::ThinGap => "thin gap",
        Kind::ThinWall => "thin wall",
    }
}

/// The kind's key (`short_line`, …) as the file stores it.
pub fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::ShortLine => "short_line",
        Kind::LooseSharpLine => "loose_sharp_line",
        Kind::NarrowFace => "narrow_face",
        Kind::ThinGap => "thin_gap",
        Kind::ThinWall => "thin_wall",
    }
}

fn action_value(action: Action) -> Value {
    match action {
        Action::Relax => json!("relax"),
        Action::Resolve { size } => json!({"resolve": size}),
        Action::Stop => json!("stop"),
        Action::Cap => json!("cap"),
    }
}

/// The ends of lines that meet no other line: per line, which of its two
/// ends is loose (a closed line has none). An end is loose when no other
/// line passes through or ends at its point.
pub fn loose_ends(f: &FeatureLines) -> Vec<[bool; 2]> {
    let mut seen: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for line in &f.lines {
        let closed = line.first() == line.last();
        let mut pts: Vec<u32> = line.clone();
        if closed {
            pts.pop();
        }
        pts.sort_unstable();
        pts.dedup();
        for p in pts {
            *seen.entry(p).or_default() += 1;
        }
    }
    f.lines
        .iter()
        .map(|line| {
            let (a, b) = (line[0], line[line.len() - 1]);
            if a == b {
                return [false, false];
            }
            [seen.get(&a) == Some(&1), seen.get(&b) == Some(&1)]
        })
        .collect()
}

/// Length of each line of `f` and the mean turn across it (degrees).
fn measures(surface: &Surface, f: &FeatureLines) -> Vec<(f64, f64)> {
    f.lines
        .iter()
        .map(|points| {
            let mut total = 0.0;
            let mut turn = 0.0;
            for pair in points.windows(2) {
                if let Some(e) = surface.edge_between(pair[0], pair[1]) {
                    let edge = &surface.edges[e];
                    total += edge.length;
                    turn += edge.length * edge.turn.to_degrees();
                }
            }
            (total, if total > 0.0 { turn / total } else { 0.0 })
        })
        .collect()
}

/// The lines and small features of `f` as a listing (`edge.list`,
/// `feature.small`), KoflCraft's fields and, beside them, each line's
/// loose ends and each stop's cell size that would resolve it.
pub fn listing(surface: &Surface, f: Option<&FeatureLines>) -> Result<Value, MeshError> {
    let empty = FeatureLines::default();
    let stored = f.unwrap_or(&empty);
    let mut count = [0usize; 3];
    let mut length = [0f64; 3];
    let mut by_hand = 0;
    let mut loose_total = 0;
    let loose = loose_ends(stored);
    let measured = measures(surface, stored);
    let mut lines = Vec::with_capacity(stored.lines.len());
    for (n, points) in stored.lines.iter().enumerate() {
        let (total, turn) = measured[n];
        let class = stored.class[n].clamp(0, 2) as usize;
        count[class] += 1;
        length[class] += total;
        by_hand += usize::from(stored.origin[n] == 1);
        let ends = loose[n].iter().filter(|&&l| l).count();
        loose_total += ends;
        lines.push(json!({
            "line": n,
            "class": class_name(stored.class[n]),
            "set": if stored.origin[n] == 1 { "by hand" } else { "automatic" },
            "reason": reason_text(stored.reason[n]),
            "reason_code": stored.reason[n],
            "length": total,
            "mean_turn_deg": turn,
            "closed": points.first() == points.last(),
            "points": points.len(),
            "middle": surface.points[points[points.len() / 2] as usize],
            "loose_ends": ends,
        }));
    }
    let small = small_of(f)?;
    let stops = small
        .iter()
        .filter(|s| s.feature.action == Action::Stop)
        .count();
    let caps = small
        .iter()
        .filter(|s| s.feature.action == Action::Cap)
        .count();
    let resolved = small
        .iter()
        .filter(|s| matches!(s.feature.action, Action::Resolve { .. }))
        .count();
    let small: Vec<Value> = small.iter().map(small_value).collect();
    let settings = settings_of(f)?;
    Ok(json!({
        "summary": {
            "lines": stored.lines.len(),
            "keep": {"lines": count[1], "length": length[1]},
            "relax": {"lines": count[2], "length": length[2]},
            "unmarked": {"lines": count[0], "length": length[0]},
            "set_by_hand": by_hand,
            "loose_ends": loose_total,
            "small_features": small.len(),
            "stop_the_mesh": stops,
            "capped": caps,
            "resolved": resolved,
        },
        "settings": settings,
        "lines": lines,
        "small_features": small,
    }))
}

/// One small feature as `feature.small` lists it.
pub fn small_value(s: &StoredSmall) -> Value {
    let mut v = json!({
        "number": s.number,
        "kind": kind_name(s.feature.kind),
        "kind_key": kind_key(s.feature.kind),
        "size": s.feature.size,
        "cell": s.feature.cell,
        "location": s.feature.location,
        "area": s.feature.area,
        "lines": s.feature.lines,
        "action": action_value(s.feature.action),
        "set": if s.by_hand { "by hand" } else { "automatic" },
    });
    if s.fix_in_cad {
        v["fix_in_cad"] = json!(true);
    }
    if s.feature.action == Action::Stop {
        v["resolve_cell_size"] = json!(s.feature.size / GAP_CELLS);
    }
    v
}

// ---- the session -------------------------------------------------------------

impl Editor {
    /// The feature lines of the table now.
    pub fn features(&self) -> Option<&FeatureLines> {
        self.table.features.as_deref()
    }

    /// Make `f` the table's feature lines, as one undo step of `tool`.
    pub(crate) fn commit_lines(&mut self, tool: &str, f: FeatureLines) {
        let mut t = self.table.clone();
        t.features = Some(Arc::new(f));
        self.commit(tool, t);
    }
}

/// The surface of the open model as the crate holds it, made once.
pub(crate) fn lines_surface(mesh: &Mesh, e: &mut Editor) -> Result<Arc<Surface>, MeshError> {
    if let Some(s) = &e.lines_surface {
        return Ok(s.clone());
    }
    let s = Arc::new(surface_of(mesh)?);
    e.lines_surface = Some(s.clone());
    Ok(s)
}

/// What a step of the lines changed, for the tools' answers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LinesDone {
    pub tool: String,
    /// The lines marked by hand (`edge.set`), numbered as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<usize>,
}

impl crate::Session {
    /// The open surface model, its patch editor and the crate's surface
    /// (PATCH005 without a surface model, PREP004 when it cannot carry
    /// lines).
    pub(crate) fn lines_parts(&mut self) -> Result<(&mut Editor, Arc<Surface>), MeshError> {
        self.patch_editor()?;
        let (Some(m), Some(e)) = (self.mesh.as_ref(), self.patches.as_mut()) else {
            return Err(err("PATCH005", "no surface model is open"));
        };
        let surface = lines_surface(&m.mesh, e)?;
        Ok((e, surface))
    }

    /// The crate's surface of the open model (for the read-only tools).
    pub fn lines_geometry(&mut self) -> Result<Arc<Surface>, MeshError> {
        Ok(self.lines_parts()?.1)
    }

    /// Step 1: detect the lines with `options` and store them unmarked;
    /// marks set by hand stay (`edge.detect`).
    pub fn edge_detect(&mut self, options: DetectOptions) -> Result<LinesDone, MeshError> {
        check_angles(&options)?;
        let (e, surface) = self.lines_parts()?;
        let f = detect_lines(&surface, &e.table.facet_patch, e.features(), options)?;
        e.commit_lines("edge.detect", f);
        self.display.edge_lines.selected.clear();
        self.display.edge_lines.preview = None;
        self.redraw();
        Ok(LinesDone {
            tool: "edge.detect".into(),
            marked: Vec::new(),
        })
    }

    /// Step 2: propose keep or relax and find the small features
    /// (`edge.propose`); `detect` finds the lines with other angles first.
    pub fn edge_propose(
        &mut self,
        cell_size: Option<f64>,
        min_size: Option<f64>,
        detect: Option<DetectOptions>,
    ) -> Result<LinesDone, MeshError> {
        if let Some(d) = &detect {
            check_angles(d)?;
        }
        let (e, surface) = self.lines_parts()?;
        let f = propose_lines(
            &surface,
            &e.table.facet_patch,
            e.features(),
            cell_size,
            min_size,
            detect,
        )?;
        e.commit_lines("edge.propose", f);
        self.display.edge_lines.selected.clear();
        self.display.edge_lines.preview = None;
        self.redraw();
        Ok(LinesDone {
            tool: "edge.propose".into(),
            marked: Vec::new(),
        })
    }

    /// Mark lines by hand (`edge.set`).
    pub fn edge_set(
        &mut self,
        selection: &Selection,
        class: SetClass,
    ) -> Result<LinesDone, MeshError> {
        let (e, surface) = self.lines_parts()?;
        let Some(f) = e.features() else {
            return Err(err(
                "PREP003",
                "the surface has no feature lines yet: run edge.detect or edge.propose first",
            ));
        };
        let (f, marked) = set_lines(&surface, &e.table.facet_patch, f, selection, class)?;
        e.commit_lines("edge.set", f);
        // line numbers can change: the selection would name other lines
        self.display.edge_lines.selected.clear();
        self.redraw();
        Ok(LinesDone {
            tool: "edge.set".into(),
            marked,
        })
    }

    /// Let the mesh go over small features, or hand them back to the
    /// rule (`feature.small`).
    pub fn feature_small(
        &mut self,
        numbers: &[usize],
        relax: bool,
    ) -> Result<LinesDone, MeshError> {
        let (e, surface) = self.lines_parts()?;
        let Some(f) = e.features() else {
            return Err(err(
                "PREP007",
                "the surface lists no small features: run edge.propose first",
            ));
        };
        let f = set_small(&surface, &e.table.facet_patch, f, numbers, relax)?;
        e.commit_lines("feature.small", f);
        self.redraw();
        Ok(LinesDone {
            tool: "feature.small".into(),
            marked: Vec::new(),
        })
    }

    /// The lines a detection with `options` finds, drawn in place of the
    /// stored ones until it is stored or cleared (the live slider; no
    /// undo step). `None` clears.
    pub fn edge_preview(&mut self, options: Option<DetectOptions>) -> Result<usize, MeshError> {
        let lines = match options {
            None => None,
            Some(o) => {
                check_angles(&o)?;
                let (e, surface) = self.lines_parts()?;
                let d = mesh_features::detect(&surface, &o, Some(&patch_ids(&e.table.facet_patch)));
                Some(Arc::new(
                    d.lines.into_iter().map(|l| l.points).collect::<Vec<_>>(),
                ))
            }
        };
        let n = lines.as_ref().map_or(0, |l| l.len());
        self.display.edge_lines.preview = lines;
        self.redraw();
        Ok(n)
    }

    /// The lines and small features of the open model (`edge.list`).
    pub fn edge_listing(&mut self) -> Result<Value, MeshError> {
        let (e, surface) = self.lines_parts()?;
        listing(&surface, e.features())
    }
}

/// How a pick changes the selection of lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectMode {
    /// The picked lines become the selection.
    #[default]
    Set,
    /// They join it (Shift).
    Add,
    /// They leave it (Ctrl or Cmd).
    Remove,
}

impl crate::Session {
    /// The lines drawn now: the stored ones (not the slider's preview).
    fn drawn_lines(&self) -> Option<Arc<FeatureLines>> {
        self.display.edge_lines.lines.clone()
    }

    /// Whether the world point `p` is seen at its screen point `ndc`: the
    /// ray there hits nothing nearer than `p` (a tolerance of a small
    /// share of the model's size).
    fn seen(&self, p: [f64; 3], ndc: [f64; 2]) -> bool {
        let Some(m) = self.mesh.as_ref() else {
            return false;
        };
        let aspect = self.aspect();
        let near = 2e-3 * m.surface.radius.max(1e-300);
        match crate::pick::pick(&m.surface, &self.camera, ndc, aspect) {
            None => true,
            Some(h) => {
                let (start, _) = self.camera.ray(ndc, aspect);
                let d = (glam::DVec3::from(p) - start).length();
                h.distance + near >= d
                    || (glam::DVec3::from(h.point) - glam::DVec3::from(p)).length() <= near
            }
        }
    }

    /// The line under the screen point `ndc` (-1..1, y up): the nearest
    /// line seen within `tolerance` (in the units of the screen's
    /// height, -1..1 spanning 2), with the point on it that is nearest.
    pub fn edge_at(&self, ndc: [f64; 2], tolerance: f64) -> Option<usize> {
        let f = self.drawn_lines()?;
        let m = self.mesh.as_ref()?;
        let aspect = self.aspect();
        let project = self
            .camera
            .projector(m.surface.origin, m.surface.radius, aspect);
        let pts = &m.mesh.points;
        // candidates, nearest first: (screen distance, line, point, ndc)
        let mut near: Vec<(f64, usize, [f64; 3], [f64; 2])> = Vec::new();
        for (n, line) in f.lines.iter().enumerate() {
            if !self.display.edge_lines.shows(f.class[n]) {
                continue;
            }
            let mut best: Option<(f64, [f64; 3], [f64; 2])> = None;
            for w in line.windows(2) {
                let (a3, b3) = (pts[w[0] as usize], pts[w[1] as usize]);
                let (Some(a), Some(b)) = (project(a3), project(b3)) else {
                    continue;
                };
                // in units of the height: x scaled by the aspect
                let (ax, bx, px) = (a[0] * aspect, b[0] * aspect, ndc[0] * aspect);
                let (dx, dy) = (bx - ax, b[1] - a[1]);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((px - ax) * dx + (ndc[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (qx, qy) = (ax + t * dx, a[1] + t * dy);
                let d = ((qx - px).powi(2) + (qy - ndc[1]).powi(2)).sqrt();
                if d <= tolerance && best.is_none_or(|b| d < b.0) {
                    let q3 = [0, 1, 2].map(|k| a3[k] + t * (b3[k] - a3[k]));
                    best = Some((d, q3, [qx / aspect, qy]));
                }
            }
            if let Some((d, q, at)) = best {
                near.push((d, n, q, at));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter()
            .take(8)
            .find(|&(_, _, q, at)| self.seen(q, at))
            .map(|(_, n, _, _)| n)
    }

    /// The lines with a point seen inside the screen box `[lo, hi]`
    /// (-1..1, y up).
    pub fn edges_in_box(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        let (Some(f), Some(m)) = (self.drawn_lines(), self.mesh.as_ref()) else {
            return Vec::new();
        };
        let project = self
            .camera
            .projector(m.surface.origin, m.surface.radius, self.aspect());
        let pts = &m.mesh.points;
        let inside = |q: [f64; 2]| (0..2).all(|k| q[k] >= lo[k] && q[k] <= hi[k]);
        (0..f.lines.len())
            .filter(|&n| self.display.edge_lines.shows(f.class[n]))
            .filter(|&n| {
                f.lines[n].iter().any(|&p| {
                    let p3 = pts[p as usize];
                    project(p3).is_some_and(|q| inside(q) && self.seen(p3, q))
                })
            })
            .collect()
    }

    /// Change the selection of lines by `picked` (`edge.select`).
    pub fn edge_select(&mut self, picked: &[usize], mode: SelectMode) -> Result<(), MeshError> {
        let n = self.drawn_lines().map_or(0, |f| f.lines.len());
        if let Some(&k) = picked.iter().find(|&&k| k >= n) {
            return Err(err(
                "PREP005",
                format!("there is no line {k}; the surface has {n} lines"),
            ));
        }
        let sel = &mut self.display.edge_lines.selected;
        match mode {
            SelectMode::Set => *sel = picked.to_vec(),
            SelectMode::Add => sel.extend_from_slice(picked),
            SelectMode::Remove => sel.retain(|k| !picked.contains(k)),
        }
        sel.sort_unstable();
        sel.dedup();
        self.redraw();
        Ok(())
    }

    /// The line under the pointer, outlined (`None` for none).
    pub fn edge_hover(&mut self, line: Option<usize>) {
        if self.display.edge_lines.hover != line {
            self.display.edge_lines.hover = line;
            self.redraw();
        }
    }

    /// Show or hide a class of lines (0 unmarked, 1 keep, 2 relax) or,
    /// with `None`, the loose ends.
    pub fn edge_show(&mut self, class: Option<i8>, on: bool) {
        let d = &mut self.display.edge_lines;
        match class {
            Some(c) => d.shown[c.clamp(0, 2) as usize] = on,
            None => d.loose_shown = on,
        }
        self.redraw();
    }

    /// Frame small feature `number`: the view centres on it and shows a
    /// box of a few times its size and cell around it.
    pub fn feature_go(&mut self, number: usize) -> Result<StoredSmall, MeshError> {
        let (e, _) = self.lines_parts()?;
        let small = small_of(e.features())?;
        let Some(s) = small.into_iter().find(|s| s.number == number) else {
            return Err(err(
                "PREP005",
                format!("there is no small feature {number}"),
            ));
        };
        let r = 6.0 * s.feature.size.max(s.feature.cell).max(1e-9);
        let c = s.feature.location;
        let b = murmel_mesh::Bounds {
            min: [c[0] - r, c[1] - r, c[2] - r],
            max: [c[0] + r, c[1] + r, c[2] + r],
        };
        let aspect = self.aspect();
        self.camera.fit(&b, aspect);
        Ok(s)
    }
}

/// The angles of a detection: each above 0 and below 180 degrees, the
/// weak one not above the strong one (PREP005).
pub fn check_angles(o: &DetectOptions) -> Result<(), MeshError> {
    for (name, v) in [
        ("strong_deg", o.strong_deg),
        ("weak_deg", o.weak_deg),
        ("corner_deg", o.corner_deg),
        ("continue_deg", o.continue_deg),
    ] {
        if !(v.is_finite() && v > 0.0 && v < 180.0) {
            return Err(err(
                "PREP005",
                format!("{name} must be above 0 and below 180 degrees"),
            ));
        }
    }
    if o.weak_deg > o.strong_deg {
        return Err(err("PREP005", "weak_deg must not be above strong_deg"));
    }
    Ok(())
}

/// The detection options for a strong angle from the slider: the weak
/// angle half of it, as the crate's defaults (40 and 20) are.
pub fn options_at(strong_deg: f64) -> DetectOptions {
    DetectOptions {
        strong_deg,
        weak_deg: strong_deg / 2.0,
        ..DetectOptions::default()
    }
}

// ---- drawing -----------------------------------------------------------------

/// The feature lines as the view draws them: the lines (from the patch
/// editor's table), the slider's preview, the selection, the line under
/// the pointer and which classes show. Not an undo step of the camera
/// journal: the panel's own history holds the lines.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeDraw {
    pub lines: Option<Arc<FeatureLines>>,
    /// The lines a live detection found (the slider while dragged),
    /// drawn unmarked in place of `lines`.
    pub preview: Option<Arc<Vec<Vec<u32>>>>,
    /// Selected line numbers, ascending.
    pub selected: Vec<usize>,
    /// The line under the pointer.
    pub hover: Option<usize>,
    /// Which of keep, relax, unmarked show.
    pub shown: [bool; 3],
    /// Whether loose ends show (the window draws their rings).
    pub loose_shown: bool,
}

impl Default for EdgeDraw {
    fn default() -> Self {
        EdgeDraw {
            lines: None,
            preview: None,
            selected: Vec::new(),
            hover: None,
            shown: [true; 3],
            loose_shown: true,
        }
    }
}

impl EdgeDraw {
    /// Whether line `n` of class `class` shows.
    pub fn shows(&self, class: i8) -> bool {
        self.shown[class.clamp(0, 2) as usize]
    }
}

/// Take the lines of the patch editor into the display, or before any
/// edit the lines the surface file brought (none without a surface
/// model).
pub(crate) fn ensure(
    d: &mut crate::Display,
    editor: Option<&Editor>,
    opened: Option<&FeatureLines>,
    surface_model: bool,
) {
    let edited = editor.filter(|_| surface_model);
    let same = match (edited, &d.edge_lines.lines) {
        (Some(e), shown) => match (shown, &e.table.features) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        },
        (None, shown) => match (shown, opened.filter(|_| surface_model)) {
            (Some(a), Some(b)) => **a == *b,
            (None, None) => true,
            _ => false,
        },
    };
    if !same {
        let want = match edited {
            Some(e) => e.table.features.clone(),
            None => opened
                .filter(|_| surface_model)
                .map(|f| Arc::new(f.clone())),
        };
        d.edge_lines.lines = want;
        let n = d.edge_lines.lines.as_ref().map_or(0, |f| f.lines.len());
        d.edge_lines.selected.retain(|&k| k < n);
        if d.edge_lines.hover.is_some_and(|h| h >= n) {
            d.edge_lines.hover = None;
        }
    }
    if !surface_model {
        d.edge_lines.preview = None;
    }
}

/// Draw the feature lines of `display` into the lines of `s` that hide
/// behind faces: kept and unmarked solid, relaxed dashed, the selected
/// and the hovered line in the selection colour.
pub(crate) fn append(
    s: &mut crate::surface::Surface,
    mesh: &Mesh,
    tokens: &crate::theme::Tokens,
    display: &crate::Display,
) {
    crate::zones::append_ghost(s, tokens, display);
    crate::heal::append(s, tokens, display);
    let draw = &display.edge_lines;
    let o = s.origin;
    let at = |p: u32| -> Option<[f32; 3]> {
        mesh.points
            .get(p as usize)
            .map(|q| [0, 1, 2].map(|k| (q[k] - o[k]) as f32))
    };
    let field = &tokens.mesh.field;
    if let Some(preview) = &draw.preview {
        let c = field.edge_unmarked.linear();
        if draw.shown[0] {
            for line in preview.iter() {
                for w in line.windows(2) {
                    if let (Some(a), Some(b)) = (at(w[0]), at(w[1])) {
                        s.stream_positions.extend([a, b]);
                        s.stream_colors.extend([c, c]);
                    }
                }
            }
        }
        return;
    }
    let Some(f) = &draw.lines else {
        return;
    };
    let colors = [
        field.edge_unmarked.linear(),
        field.edge_keep.linear(),
        field.edge_relax.linear(),
    ];
    // dashes of a relaxed line: 1.2 % of the model's radius
    let dash = (s.radius * 0.012).max(1e-12) as f32;
    for (n, line) in f.lines.iter().enumerate() {
        let class = f.class[n].clamp(0, 2);
        let marked = draw.selected.binary_search(&n).is_ok() || draw.hover == Some(n);
        if !draw.shows(class) && !marked {
            continue;
        }
        // the selected and the hovered line take the selection colour,
        // solid, over their class's look
        let c = if marked {
            tokens.mesh.selection.linear()
        } else {
            colors[class as usize]
        };
        if marked {
            for w in line.windows(2) {
                if let (Some(a), Some(b)) = (at(w[0]), at(w[1])) {
                    s.stream_positions.extend([a, b]);
                    s.stream_colors.extend([c, c]);
                }
            }
            continue;
        }
        if class == 2 {
            // dashed, along the whole line so the dashes run on: dash k
            // covers [2k d, (2k + 1) d] of the length along the line,
            // counted by index (a float stepping along can stall)
            let d = dash as f64;
            let mut run = 0.0f64;
            for w in line.windows(2) {
                let (Some(a), Some(b)) = (at(w[0]), at(w[1])) else {
                    continue;
                };
                let len = (((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2))
                    as f64)
                    .sqrt();
                if len <= 0.0 {
                    continue;
                }
                let p = |u: f64| {
                    let t = ((u - run) / len).clamp(0.0, 1.0) as f32;
                    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
                };
                let first = (run / (2.0 * d)).floor() as u64;
                let last = ((run + len) / (2.0 * d)).ceil() as u64;
                if last - first > 100_000 {
                    // too fine to see: solid
                    s.stream_positions.extend([a, b]);
                    s.stream_colors.extend([c, c]);
                } else {
                    for k in first..=last {
                        let u0 = (2 * k) as f64 * d;
                        let (lo, hi) = (u0.max(run), (u0 + d).min(run + len));
                        if hi > lo {
                            s.stream_positions.extend([p(lo), p(hi)]);
                            s.stream_colors.extend([c, c]);
                        }
                    }
                }
                run += len;
            }
        } else {
            // kept lines thick (card 3 of 2026-12-10), unmarked thin
            let thick = class == 1;
            for w in line.windows(2) {
                if let (Some(a), Some(b)) = (at(w[0]), at(w[1])) {
                    if thick {
                        s.thick_positions.extend([a, b]);
                        s.thick_colors.extend([c, c]);
                    } else {
                        s.stream_positions.extend([a, b]);
                        s.stream_colors.extend([c, c]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed box of 12 triangles, two patches (top and the rest).
    fn cube() -> (Surface, Vec<u32>) {
        let p: Vec<[f64; 3]> = (0..8)
            .map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64])
            .collect();
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let mut t = Vec::new();
        for q in quads {
            t.push([q[0], q[1], q[2]]);
            t.push([q[0], q[2], q[3]]);
        }
        let patch = (0..12).map(|k| u32::from(k / 2 == 1)).collect();
        (Surface::new(p, t).unwrap(), patch)
    }

    /// Invariant: detection then proposal store one class, origin and
    /// reason per line, the settings carry the cell size and a sixth of
    /// it as min size, and a mark by hand survives a new proposal with
    /// another cell size (PM-06). Breaks if the stored arrays fall out of
    /// step or hand marks are lost on a new proposal.
    #[test]
    fn marks_by_hand_survive_a_new_proposal() {
        let (s, patch) = cube();
        let f = detect_lines(&s, &patch, None, DetectOptions::default()).unwrap();
        assert!(!f.lines.is_empty());
        assert!(f.class.iter().all(|&c| c == 0));
        let f = propose_lines(&s, &patch, Some(&f), Some(0.2), None, None).unwrap();
        assert_eq!(f.lines.len(), f.class.len());
        let st = settings_of(Some(&f)).unwrap();
        assert_eq!(st.cell_size, Some(0.2));
        assert!((st.min_size.unwrap() - 0.2 / 6.0).abs() < 1e-15);
        // a sharp line that is no border: the cube's edges inside patch 0
        let n = f.reason.iter().position(|&r| r == 3).expect("a sharp line");
        let sel = Selection {
            lines: vec![n],
            ..Default::default()
        };
        let (g, marked) = set_lines(&s, &patch, &f, &sel, SetClass::Relax).unwrap();
        assert_eq!(marked, [n]);
        assert!(g.reason.contains(&Reason::RelaxedByHand.code()));
        let h = propose_lines(&s, &patch, Some(&g), Some(0.3), None, None).unwrap();
        assert!(h.reason.contains(&Reason::RelaxedByHand.code()));
        // back to automatic: no hand mark left
        let k = h.reason.iter().position(|&r| r == 20).unwrap();
        let sel = Selection {
            lines: vec![k],
            ..Default::default()
        };
        let (a, _) = set_lines(&s, &patch, &h, &sel, SetClass::Auto).unwrap();
        assert!(a.origin.iter().all(|&o| o == 0));
    }

    /// Invariant: a border between two patches cannot be relaxed
    /// (PREP006) and the listing names every line once with KoflCraft's
    /// keys. Breaks if borders lose their fixed keep.
    #[test]
    fn borders_stay_kept() {
        let (s, patch) = cube();
        let f = propose_lines(&s, &patch, None, Some(0.2), None, None).unwrap();
        let n = f
            .reason
            .iter()
            .position(|&r| r == 2)
            .expect("a patch border");
        let sel = Selection {
            lines: vec![n],
            ..Default::default()
        };
        assert_eq!(
            set_lines(&s, &patch, &f, &sel, SetClass::Relax)
                .unwrap_err()
                .code,
            "PREP006"
        );
        let l = listing(&s, Some(&f)).unwrap();
        assert_eq!(l["lines"].as_array().unwrap().len(), f.lines.len());
        assert_eq!(l["summary"]["lines"], f.lines.len());
        assert!(l["settings"]["cell_size"].is_number());
    }

    /// Invariant: an end that meets no other line is loose; a closed line
    /// and two lines that share an end have none. Breaks if loose ends
    /// count shared corners.
    #[test]
    fn loose_ends_meet_nothing() {
        let f = FeatureLines {
            lines: vec![vec![0, 1, 2], vec![2, 3], vec![5, 6, 7, 5]],
            class: vec![0; 3],
            origin: vec![0; 3],
            reason: vec![0; 3],
            ..Default::default()
        };
        assert_eq!(
            loose_ends(&f),
            [[true, false], [false, true], [false, false]]
        );
    }
}
