//! The Heal step of Prepare for meshing (requirements PM-17, PM-18,
//! `docs/heal-and-problem-zones.md` section 3): what keeps KoflCraft from
//! meshing a surface, and its repair.
//!
//! Every check and every repair is KoflCraft's (`mesh_features::heal`,
//! [`Healing`]), the code `kofl heal` and `kofl mesh` run, so both programs
//! list the same items and make the same surface of them. This module keeps
//! the last check, puts a healed surface in place of the open one with its
//! patches ([`Session::heal_repair`], one undo step of the panel) and
//! outlines an item in the view ([`Session::heal_go`]).

use std::sync::{Arc, Mutex, PoisonError};

use glam::DVec3;
use mesh_features::{HealItem, HealKind, HealLog, HealOptions, HealReport, Healing, Repair};
use murmel_mesh::surface_file::HEAL_LOG_KEY;
use murmel_mesh::{Mesh, MeshError, PatchRole};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Session;
use crate::camera::StandardView;
use crate::patches::patch;

/// The tool a repair is the undo step of.
pub const TOOL: &str = "heal.repair";

/// The name of the patch a hole closed flat becomes.
pub const OPENING: &str = "opening";

/// A surface of up to this many facets is checked as soon as the panel
/// wants to know; a larger one when a person or a tool asks (`heal.check`):
/// 100,000 facets take about 0.4 s.
pub const CHECK_AT_ONCE: usize = 100_000;

/// The items of one answer; the rest is counted.
pub const LISTED: usize = 200;

/// The rows of the Heal step in order, with the kinds of items in each.
pub const CHECKS: [(&str, &[HealKind]); 8] = [
    ("near_equal_points", &[HealKind::NearPoints]),
    (
        "duplicates_and_slivers",
        &[
            HealKind::DuplicateTriangles,
            HealKind::ZeroArea,
            HealKind::Needles,
        ],
    ),
    ("winding", &[HealKind::Winding, HealKind::InwardShell]),
    ("holes", &[HealKind::Hole, HealKind::OpenBorder]),
    ("non_manifold", &[HealKind::NonManifold, HealKind::Fin]),
    ("loose_pieces", &[HealKind::LoosePiece]),
    ("self_intersections", &[HealKind::SelfIntersection]),
    ("almost_planar_openings", &[HealKind::AlmostPlanar]),
];

/// What the safe repairs mend (`Healing::safe`).
const SAFE: [HealKind; 5] = [
    HealKind::NearPoints,
    HealKind::DuplicateTriangles,
    HealKind::ZeroArea,
    HealKind::Winding,
    HealKind::InwardShell,
];

fn err(message: impl Into<String>) -> MeshError {
    MeshError::new("PREP011", message)
}

/// The surface as the checks saw it, and what they found.
#[derive(Clone, Debug)]
pub struct Checked {
    /// The points and triangles, ready to repair; triangle `f` is facet
    /// `f` of the open model.
    healing: Healing,
    pub report: HealReport,
    /// The surface it is of, and the patches of its facets.
    surface: u64,
    patches: u64,
}

/// The last check with its count, shared by the copies of a session.
#[derive(Clone, Debug, Default)]
pub struct Slot(Arc<Mutex<(u64, Option<Arc<Checked>>)>>);

/// One row of the Heal step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HealCheck {
    /// The row's key ([`CHECKS`]).
    pub check: &'static str,
    /// Its items; `None` until the surface is checked.
    pub count: Option<usize>,
    /// Those that keep KoflCraft from meshing.
    pub stops: usize,
}

/// The Heal step, as `prepare.status` and `heal.check` give it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HealStatus {
    /// Whether the checks have seen the surface as it is now. A surface of
    /// more than 100,000 facets waits for `heal.check`.
    pub checked: bool,
    pub checks: Vec<HealCheck>,
    pub items: usize,
    /// The items Auto repairs: what cannot change the shape.
    pub safe: usize,
    /// Whether KoflCraft cannot mesh the surface as it is.
    pub refused: bool,
    /// Whether the triangles can be repaired here: not those of a CAD
    /// model, which are cut from its faces.
    pub repairable: bool,
    /// Points closer than this are one point.
    pub weld_tolerance: f64,
    /// The repairs done to this surface, in words.
    pub log: Vec<String>,
}

/// What to repair.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Repairs {
    /// What cannot change the shape: near points joined, duplicates and
    /// triangles without area out, every shell wound outward.
    Safe,
    /// Also what the checks propose for the rest.
    All,
    /// These items, each by its default or all by one repair.
    Items(Vec<u32>, Option<Repair>),
}

/// What a repair did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Healed {
    /// False when there was nothing to repair.
    pub changed: bool,
    /// The repairs done, in words.
    pub repairs: Vec<String>,
    pub facets_before: usize,
    pub facets: usize,
    /// The patches of the holes closed flat; they have no role yet.
    pub openings: Vec<String>,
    /// Patches that kept no facet.
    pub removed: Vec<String>,
    /// Marks of feature lines set by hand that found no line.
    pub lost_marks: usize,
}

/// An item as the view outlines it.
#[derive(Clone, Debug, PartialEq)]
pub struct HealDraw {
    pub number: u32,
    pub segments: Vec<[[f64; 3]; 2]>,
}

/// A number that is the same for the same values only (FNV-1a on words).
fn mark(words: impl Iterator<Item = u64>) -> u64 {
    words.fold(0xcbf2_9ce4_8422_2325, |h, w| {
        (h ^ w).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23)
    })
}

pub(crate) fn surface_mark(mesh: &Mesh) -> u64 {
    let points = mesh.points.iter().flatten().map(|c| c.to_bits());
    let nodes = mesh.boundary.nodes.iter().map(|&n| u64::from(n));
    mark(points.chain(nodes))
}

fn patch_mark(mesh: &Mesh) -> u64 {
    mark(mesh.boundary_patch.iter().map(|&p| u64::from(p)))
}

/// The list of the repairs done to `mesh`.
fn log_of(mesh: &Mesh) -> Option<HealLog> {
    serde_json::from_str(mesh.metadata.get(HEAL_LOG_KEY)?).ok()
}

fn check(mesh: &Mesh) -> Result<Checked, MeshError> {
    let b = &mesh.boundary;
    let mut triangles = Vec::with_capacity(b.len());
    for f in 0..b.len() {
        let &[a, c, d] = b.get(f) else {
            return Err(err(format!(
                "facet {f} has {} points; the Heal step checks surfaces of triangles",
                b.get(f).len()
            )));
        };
        triangles.push([a, c, d]);
    }
    let refused = |e: mesh_features::HealingError| err(e.to_string());
    let mut healing = Healing::new(&mesh.points, &triangles).map_err(refused)?;
    healing.log = log_of(mesh).unwrap_or_else(|| HealLog {
        source: mesh.metadata.get("stl_sha256").cloned(),
        entries: Vec::new(),
    });
    let of: Vec<i32> = mesh.boundary_patch.iter().map(|&p| p as i32).collect();
    let mut report = healing
        .check_with(&of, &HealOptions::default())
        .map_err(refused)?;
    if mesh.step.is_some() {
        // the bodies of a CAD model and their cavities are pieces by design
        report.loose_pieces.retain(|i| i.stops_mesh);
    }
    Ok(Checked {
        healing,
        report,
        surface: surface_mark(mesh),
        patches: patch_mark(mesh),
    })
}

/// The repairs a person can choose for `item`, the default first; none
/// where only the CAD model can be mended. Points taken apart at an edge of
/// more than two triangles come together again in every file, so that
/// repair is not offered.
pub fn choices(item: &HealItem) -> Vec<Repair> {
    let lasting = |r: &Repair| {
        !matches!(
            r,
            Repair::Keep | Repair::ByHand | Repair::SplitNonManifold | Repair::MatchEdges
        )
    };
    item.choices().into_iter().filter(lasting).collect()
}

/// The key of a repair's name in the panel (`heal-option-<key>`).
pub fn repair_key(r: &Repair) -> &'static str {
    use mesh_features::Fill;
    match r {
        Repair::Weld { .. } => "weld",
        Repair::Remove => "remove",
        Repair::Flip | Repair::OrientOutward => "flip",
        Repair::FillHole { fill: Fill::Flat } => "opening",
        Repair::FillHole { fill: Fill::Smooth } => "fill_smooth",
        Repair::RemoveFin => "remove_fin",
        Repair::RemovePieces => "remove_pieces",
        Repair::Flatten => "flatten",
        Repair::RepairIntersections => "repair",
        Repair::SplitNonManifold => "split",
        Repair::MatchEdges | Repair::Keep | Repair::ByHand => "keep",
    }
}

/// [`repair_key`] of a repair as [`Session::heal_items`] gives it.
pub fn repair_name(repair: &Value) -> &'static str {
    serde_json::from_value::<Repair>(repair.clone()).map_or("keep", |r| repair_key(&r))
}

fn item_value(i: &HealItem) -> Value {
    let row = CHECKS.iter().find(|(_, kinds)| kinds.contains(&i.kind));
    json!({
        "number": i.number,
        "check": row.map(|r| r.0),
        "code": i.code(),
        "kind": i.kind,
        "what": i.words(),
        "size": i.size,
        "at": i.at,
        "bounds": i.bounds,
        "triangles": i.triangles.len(),
        "stops_mesh": i.stops_mesh,
        "repairs": choices(i),
    })
}

/// The lines that outline `item`: its edges, else its triangles.
fn outline(c: &Checked, item: &HealItem) -> Vec<[[f64; 3]; 2]> {
    /// Enough to see a large item by.
    const TRIANGLES: usize = 20_000;
    let p = |v: u32| c.healing.points[v as usize];
    let mut out: Vec<[[f64; 3]; 2]> = item.edges.iter().map(|e| e.map(p)).collect();
    if out.is_empty() {
        for &t in item.triangles.iter().take(TRIANGLES) {
            let [a, b, d] = c.healing.triangles[t as usize].map(p);
            out.extend([[a, b], [b, d], [d, a]]);
        }
    }
    out
}

/// Draw the outlined item of the Heal step in the selection colour.
pub(crate) fn append(
    s: &mut crate::surface::Surface,
    tokens: &crate::theme::Tokens,
    display: &crate::Display,
) {
    let Some(draw) = &display.heal else {
        return;
    };
    let o = s.origin;
    let c = tokens.mesh.selection.linear();
    for line in &draw.segments {
        let q = line.map(|v| [0, 1, 2].map(|k| (v[k] - o[k]) as f32));
        s.thick_positions.extend(q);
        s.thick_colors.extend([c, c]);
    }
}

/// The Heal step of the surface model `mesh`, with its check `c` when it
/// has one.
fn status_of(mesh: &Mesh, c: Option<&Checked>) -> HealStatus {
    let warned = |codes: &[&str]| mesh.warnings.iter().any(|w| codes.contains(&w.code));
    let checks = CHECKS
        .iter()
        .map(|&(check, kinds)| {
            let items = || {
                c.into_iter()
                    .flat_map(|c| kinds.iter().flat_map(|&k| c.report.list(k)))
            };
            HealCheck {
                check,
                count: c.map(|_| items().count()),
                stops: items().filter(|i| i.stops_mesh).count(),
            }
        })
        .collect();
    let b = mesh.bounds();
    HealStatus {
        checked: c.is_some(),
        checks,
        items: c.map_or(0, |c| c.report.items().count()),
        safe: c.map_or(0, |c| SAFE.iter().map(|&k| c.report.list(k).len()).sum()),
        // the checks look past points that only need joining; the file as
        // it is stays open there. KoflCraft meshes one closed shell, so a
        // sound second one is too many.
        refused: warned(&["MESH022", "MESH023", "MESH024", "MESH025", "MESH026"])
            || c.is_some_and(|c| c.report.stops_mesh() || !c.report.loose_pieces.is_empty()),
        repairable: mesh.step.is_none(),
        weld_tolerance: match c {
            Some(c) => c.report.weld_tol,
            None if b.is_empty() => 0.0,
            None => 2.0 * b.radius() * 1e-6,
        },
        log: log_of(mesh)
            .map(|l| l.entries.iter().map(|e| e.words()).collect())
            .unwrap_or_default(),
    }
}

impl Session {
    /// The check of the open surface: the last one while the triangles are
    /// the same, else a new one. `again` also asks for one when patches
    /// changed since, which the check for almost flat openings looks at.
    pub fn heal_checked(&self, again: bool) -> Result<Arc<Checked>, MeshError> {
        let mesh = self.surface_model()?;
        if let Some(c) = self.heal_known(mesh)
            && (!again || c.patches == patch_mark(mesh))
        {
            return Ok(c);
        }
        let c = Arc::new(check(mesh)?);
        let mut slot = self
            .heal_slot
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *slot = (slot.0 + 1, Some(c.clone()));
        Ok(c)
    }

    /// How many checks were made: a new number says that the list may be
    /// another one (a cache key for the window).
    pub fn heal_count(&self) -> u64 {
        self.heal_slot
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    pub(crate) fn surface_model(&self) -> Result<&Arc<Mesh>, MeshError> {
        match &self.mesh {
            Some(m) if crate::patches::editable(m) => Ok(&m.mesh),
            _ => Err(MeshError::new(
                "PATCH005",
                "the Heal step needs an open surface model (an STL, a STEP or a surface file)",
            )),
        }
    }

    /// The last check, if it is of `mesh`.
    fn heal_known(&self, mesh: &Mesh) -> Option<Arc<Checked>> {
        let slot = self
            .heal_slot
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        slot.1.clone().filter(|c| c.surface == surface_mark(mesh))
    }

    /// The Heal step of the open surface; a small one is checked now.
    pub fn heal_status(&self) -> Option<HealStatus> {
        let mesh = self.surface_model().ok()?;
        let c = if mesh.boundary.len() <= CHECK_AT_ONCE {
            self.heal_checked(false).ok()
        } else {
            self.heal_known(mesh)
        };
        Some(status_of(mesh, c.as_deref()))
    }

    /// The items of the check with the repairs to choose from: the first
    /// [`LISTED`], and how many there are.
    pub fn heal_items(&self, again: bool) -> Result<(Vec<Value>, usize), MeshError> {
        let c = self.heal_checked(again)?;
        let repairable = self.surface_model()?.step.is_none();
        let items = c.report.items().take(LISTED).map(|i| {
            let mut v = item_value(i);
            if !repairable {
                v["repairs"] = json!([]);
            }
            v
        });
        Ok((items.collect(), c.report.items().count()))
    }

    /// Frame item `number` of the check and outline it.
    pub fn heal_go(&mut self, number: u32) -> Result<Value, MeshError> {
        let c = self.heal_checked(false)?;
        let Some(item) = c.report.items().find(|i| i.number == number) else {
            return Err(err(format!(
                "the check of this surface has no item {number}"
            )));
        };
        // the item with room around it; one that is hardly larger than the
        // points' joining distance gets a cross at its place
        let [lo, hi] = item.bounds;
        let half = (0..3).map(|k| 0.5 * (hi[k] - lo[k])).fold(0.0, f64::max);
        let least = (20.0 * c.report.weld_tol).max(1e-12);
        let r = 2.0 * half.max(least);
        let middle = [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]));
        let bounds = murmel_mesh::Bounds {
            min: middle.map(|x| x - r),
            max: middle.map(|x| x + r),
        };
        let mut segments = outline(&c, item);
        if half < least {
            segments.extend((0..3).map(|k| {
                let mut arm = [middle; 2];
                arm[0][k] -= 0.1 * r;
                arm[1][k] += 0.1 * r;
                arm
            }));
        }
        self.display.heal = Some(Arc::new(HealDraw { number, segments }));
        // an item on the far side of the model comes to the front
        let model = self.surface_model()?.bounds();
        let out = DVec3::from(middle) - DVec3::from(model.center());
        if out.length() > 0.1 * model.radius() && self.camera.to_eye().dot(out) < 0.0 {
            let view = StandardView::cube()
                .into_iter()
                .max_by(|a, b| a.direction().dot(out).total_cmp(&b.direction().dot(out)));
            if let Some(view) = view {
                self.camera.set_standard(view);
            }
        }
        let aspect = self.aspect();
        self.camera.fit(&bounds, aspect);
        self.redraw();
        Ok(item_value(item))
    }

    /// Repair the open surface with KoflCraft's code, as one undo step of
    /// the panel: the healed triangles take its place, each in the patch it
    /// came from; a hole closed flat is a patch of its own without a role.
    /// The file it was read from stays as it is.
    pub fn heal_repair(&mut self, repairs: &Repairs) -> Result<Healed, MeshError> {
        let mesh = self.surface_model()?.clone();
        if mesh.step.is_some() {
            return Err(err(
                "the triangles of a CAD model are cut from its faces: mend the model in the CAD program, or save it as a surface file and heal that",
            ));
        }
        let c = self.heal_checked(false)?;
        let mut h = c.healing.clone();
        let o = HealOptions::default();
        let refused = |e: mesh_features::HealingError| err(e.to_string());
        let before = h.log.entries.len();
        match repairs {
            Repairs::Safe => h.safe(&o).map(|_| ()),
            Repairs::All => h.all(&o).map(|_| ()),
            Repairs::Items(numbers, repair) => h.apply_to(&c.report, numbers, *repair, true, &o),
        }
        .map_err(refused)?;
        let facets_before = mesh.boundary.len();
        let mut done = Healed {
            facets_before,
            facets: h.triangles.len(),
            repairs: h.log.entries[before..].iter().map(|e| e.words()).collect(),
            ..Default::default()
        };
        if done.repairs.is_empty() {
            return Ok(done);
        }
        if h.triangles.is_empty() {
            return Err(err("the repair would leave no triangle"));
        }
        let log = serde_json::to_string(&h.log).map_err(|e| err(e.to_string()))?;
        let editor = self.patch_editor()?;
        let mut table = editor.table.clone();
        let first = table.patches.len() as u32;
        let facet_patch = h.patches(&table.facet_patch, first);
        for _ in 0..h.openings() {
            let name = (1..)
                .map(|n| match n {
                    1 => OPENING.to_string(),
                    n => format!("{OPENING}_{n}"),
                })
                .find(|n| table.patches.iter().all(|p| p.name != *n))
                .unwrap_or_default();
            table.patches.push(patch(&name, PatchRole::Unspecified));
            table.ids.push(editor.id());
            done.openings.push(name);
        }
        table.facet_patch = Arc::new(facet_patch);
        // an opening that a later repair took again was never there
        let gone = table.drop_empty();
        let (never, removed): (Vec<_>, Vec<_>) =
            gone.into_iter().partition(|n| done.openings.contains(n));
        done.removed = removed;
        done.openings.retain(|n| !never.contains(n));
        let healed = murmel_mesh::stl::healed(
            &mesh,
            h.points,
            &h.triangles,
            table.patches.clone(),
            (*table.facet_patch).clone(),
            log,
        );
        done.lost_marks = self.place_facets(TOOL, healed, table, 2.0 * c.report.weld_tol)?;
        done.changed = true;
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use mesh_features::{Fill, fixtures};

    use super::*;
    use crate::theme::Tokens;

    /// The made-up broken surface `name`, opened from an STL.
    fn open(name: &str) -> Session {
        let (_, (p, t)) = (fixtures::all().into_iter())
            .find(|(n, _)| *n == name)
            .unwrap();
        // the first two triangles are a solid of their own
        let text =
            fixtures::ascii_stl("inlet", &p, &t[..2]) + &fixtures::ascii_stl("walls", &p, &t[2..]);
        let path = std::env::temp_dir().join(format!("heal-{name}-{}.stl", std::process::id()));
        std::fs::write(&path, text).unwrap();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&path).unwrap();
        std::fs::remove_file(&path).ok();
        s
    }

    fn mesh(s: &Session) -> &Mesh {
        &s.mesh.as_ref().unwrap().mesh
    }

    fn sizes(s: &Session) -> Vec<(String, usize)> {
        let m = mesh(s);
        let of = |k| {
            m.boundary_patch
                .iter()
                .filter(|&&p| p as usize == k)
                .count()
        };
        (m.patches.iter().enumerate())
            .map(|(k, p)| (p.name.clone(), of(k)))
            .collect()
    }

    /// Invariant (PM-17): Auto mends what cannot change the shape on every
    /// made-up broken surface, keeps the patches, and one undo brings back
    /// the triangles of the file, a redo the healed ones; the surface file
    /// written holds the healed triangles and the list of repairs, and no
    /// digest of the STL, whose patch maps no longer fit. Breaks if the
    /// healed triangles come without their patches, if undo leaves the
    /// table of one surface on another, or if the log is lost in the file.
    #[test]
    fn auto_heals_as_one_step_and_the_file_keeps_it() {
        for name in [
            "box-with-near-points",
            "box-with-flipped-triangle",
            "inward-box",
        ] {
            let mut s = open(name);
            assert!(s.heal_status().unwrap().refused, "{name}");
            let before = mesh(&s).clone();
            let done = s.heal_repair(&Repairs::Safe).unwrap();
            assert!(done.changed && !done.repairs.is_empty(), "{name}");
            let st = s.heal_status().unwrap();
            assert!(!st.refused && st.items == 0, "{name}: {st:?}");
            assert_eq!(st.log, done.repairs);
            let inlet = ("inlet".to_string(), 2);
            assert_eq!(sizes(&s)[0], inlet, "{name}");
            let healed = mesh(&s).points.clone();
            for back in [true, false] {
                let e = s.patch_editor().unwrap();
                let table = e.table.clone();
                if back { e.undo() } else { e.redo() }.unwrap();
                s.show_patches(&table);
                let points = &mesh(&s).points;
                assert_eq!(points, if back { &before.points } else { &healed });
                assert_eq!(s.heal_status().unwrap().items == 0, !back, "{name}");
            }
            let path = std::env::temp_dir().join(format!("heal-{}.vtkhdf", std::process::id()));
            murmel_mesh::surface_file::write(&path, mesh(&s), None).unwrap();
            let read = murmel_mesh::read(&path).unwrap();
            std::fs::remove_file(&path).ok();
            assert_eq!(read.points, healed);
            assert_eq!(log_of(&read).unwrap().entries.len(), done.repairs.len());
            assert!(!read.metadata.contains_key("stl_sha256"));
        }
        // nothing to do is no undo step
        let mut s = open("box-with-hole");
        assert!(!s.heal_repair(&Repairs::Safe).unwrap().changed);
        assert!(s.patch_editor().unwrap().undo_steps().is_empty());
    }

    /// Invariant (the maintainer's card 3 of 2026-12-11): a flat hole is
    /// proposed as an opening, a patch of its own without a role, and
    /// filled smooth on request, in the patch around it. The items carry
    /// their repairs, a frame of one outlines it, and what cannot be done
    /// is refused with PREP011 and changes nothing. Breaks if a cap lands in
    /// a wall, or a wrong number repairs another item.
    #[test]
    fn a_hole_becomes_an_opening_or_wall() {
        let mut s = open("box-with-hole");
        let (items, n) = s.heal_items(true).unwrap();
        assert_eq!((n, items[0]["check"].as_str()), (1, Some("holes")));
        let names: Vec<&str> = items[0]["repairs"]
            .as_array()
            .unwrap()
            .iter()
            .map(repair_name)
            .collect();
        assert_eq!(names, ["opening", "fill_smooth"]);
        s.camera.set_standard(StandardView::BOTTOM);
        s.heal_go(1).unwrap();
        assert!(
            s.camera.to_eye().z > 0.5,
            "seen from above, where the hole is"
        );
        assert_eq!(s.display.heal.as_ref().unwrap().segments.len(), 4);
        for wrong in [
            Repairs::Items(vec![9], None),
            Repairs::Items(vec![1], Some(Repair::Flatten)),
        ] {
            assert_eq!(s.heal_repair(&wrong).unwrap_err().code, "PREP011");
        }
        assert_eq!(mesh(&s).boundary.len(), 10);
        let done = s.heal_repair(&Repairs::Items(vec![1], None)).unwrap();
        assert_eq!(done.openings, [OPENING]);
        assert_eq!(sizes(&s).last().unwrap(), &(OPENING.to_string(), 2));
        assert_eq!(
            mesh(&s).patches.last().unwrap().role,
            PatchRole::Unspecified
        );
        assert!(s.display.heal.is_none(), "the outline goes with the item");
        let mut s = open("box-with-hole");
        let smooth = Repair::FillHole { fill: Fill::Smooth };
        let done = s
            .heal_repair(&Repairs::Items(vec![1], Some(smooth)))
            .unwrap();
        assert!(done.openings.is_empty() && done.facets > done.facets_before);
        assert_eq!(sizes(&s).len(), 2);
        assert!(!s.heal_status().unwrap().refused);
    }
}
