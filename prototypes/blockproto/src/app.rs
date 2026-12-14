//! The window of the prototype: a 2D view of the curves and the blocking,
//! four tools (select and move, quad, extrude, split), snapping with a
//! marker that names the target, colour modes, a quick grid picture and a
//! panel with every switch.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use egui::{Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::Domain;
use crate::curves::{P2, add, bounds, closest_on_polyline, dist, lerp, mul, point_at_fraction, sub};
use crate::model::{
    Ctx, Doc, History, Pick, Route, Tie, Way, add_quad, cycle_route, delete_block, edge_points, key, move_corner, preview_grid, resolve,
    save, set_count, split, split_place, tfi_nodes, weld,
};
use crate::tokens::Tokens;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Quad,
    Extrude,
    Split,
}

impl Tool {
    const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Select, "Select and move", "V"),
        (Self::Quad, "Quad by four corners", "Q"),
        (Self::Extrude, "Extrude an edge", "E"),
        (Self::Split, "Split", "S"),
    ];

    fn hint(self) -> &'static str {
        match self {
            Self::Select => {
                "Click a corner, an edge or a block. Drag a corner to move it; drop it on another corner to weld. Alt: no snap."
            }
            Self::Quad => "Click four corners in any order. A click on a corner of a block shares it. Esc: start again. Alt: no snap.",
            Self::Extrude => "Drag an outer edge of a block away from it: a new block follows the pointer, its corners snap.",
            Self::Split => "Point at an edge: the cut runs through every block of its chain. Click to split.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColourMode {
    ByTie,
    PerBlock,
    PerEdge,
    One,
    ByChain,
    ByDirection,
}

impl ColourMode {
    const ALL: [Self; 6] = [
        Self::ByTie,
        Self::PerBlock,
        Self::PerEdge,
        Self::One,
        Self::ByChain,
        Self::ByDirection,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::ByTie => "By tie",
            Self::PerBlock => "Per block",
            Self::PerEdge => "Per edge",
            Self::One => "One colour",
            Self::ByChain => "By chain (cell count)",
            Self::ByDirection => "By direction of the block",
        }
    }

    fn next(self) -> Self {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Selection {
    None,
    Corner(usize),
    Edge(usize, usize),
    Block(usize),
}

/// What a new or moved corner snaps to, in this order (decision card 7,
/// answer B, in the plane). The point targets come before the curve
/// itself, or they could never win.
pub struct SnapSettings {
    pub curve_corners: bool,
    pub block_corners: bool,
    /// The points of the curve's polyline: in 3D the triangle corners.
    pub curve_points: bool,
    pub curves: bool,
    /// In pixels.
    pub radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Snap {
    pub pos: P2,
    pub tie: Tie,
    /// The corner of a block it landed on.
    pub corner: Option<usize>,
    pub label: &'static str,
}

enum Drag {
    Pan,
    Corner { v: usize },
    Extrude { a: usize, b: usize, press: P2 },
}

/// One edge as drawn: from `a` to `b`.
struct EdgeView {
    a: usize,
    b: usize,
    pts: Vec<P2>,
    way: Way,
}

/// What is drawn and hit this frame.
struct Scene {
    pos: BTreeMap<usize, P2>,
    edges: Vec<EdgeView>,
    /// Per block: its four edges as polylines, round the block.
    sides: Vec<[Vec<P2>; 4]>,
    quads: Vec<[usize; 4]>,
    chains: BTreeMap<(usize, usize), usize>,
    boundary: BTreeSet<(usize, usize)>,
}

fn scene(doc: &Doc, cx: &Ctx) -> Scene {
    let quads = doc.quads();
    let pos = doc.tops().keys().map(|&v| (v, doc.p2(cx.frame, v))).collect();
    let edges = doc
        .edges()
        .into_iter()
        .map(|(a, b)| EdgeView {
            a,
            b,
            pts: edge_points(doc, cx, a, b),
            way: resolve(doc, cx, a, b),
        })
        .collect();
    let sides = quads
        .iter()
        .map(|q| std::array::from_fn(|k| edge_points(doc, cx, q[k], q[(k + 1) % 4])))
        .collect();
    Scene {
        pos,
        edges,
        sides,
        quads,
        chains: doc.chains(),
        boundary: doc.boundary_edges(),
    }
}

fn inside(poly: &[P2], p: P2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            c = !c;
        }
    }
    c
}

fn centroid(sides: &[Vec<P2>; 4]) -> P2 {
    let mut s = [0.0, 0.0];
    for side in sides {
        s = add(s, side[0]);
    }
    mul(s, 0.25)
}

/// MurmelCraft's own fonts (Inter and JetBrains Mono, SIL OFL), read from
/// the repository's `assets/fonts`; egui's bundled fonts are not built in.
pub fn fonts() -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::empty();
    let mut add = |name: &str, bytes: &'static [u8]| {
        f.font_data
            .insert(name.to_string(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf"));
    add("jetbrains-mono", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"));
    f.families.insert(egui::FontFamily::Proportional, vec!["inter".into()]);
    f.families
        .insert(egui::FontFamily::Monospace, vec!["jetbrains-mono".into(), "inter".into()]);
    f
}

/// The split the pointer shows: its place (block, axis, cell border) and
/// the blocking it gives, or why it is refused.
type SplitPreview = ((usize, usize, usize), Result<Doc, String>);

pub struct App {
    pub domain: Domain,
    pub history: History,
    pub out: PathBuf,
    tokens: Tokens,
    pub tool: Tool,
    pub snap: SnapSettings,
    pub smart: bool,
    pub cells: usize,
    pub corner_deg: f64,
    pub colour: ColourMode,
    pub shrink: bool,
    pub fill: bool,
    pub grid: bool,
    centre: P2,
    /// Pixels per unit of length.
    zoom: f64,
    fitted: bool,
    pub picks: Vec<Pick>,
    drag: Option<Drag>,
    live: Option<Doc>,
    weld_onto: Option<usize>,
    extrude_live: Option<[Pick; 2]>,
    split_cache: Option<SplitPreview>,
    pub selection: Selection,
    pub message: Option<(String, bool)>,
    canvas_hovered: bool,
    tab: bool,
    /// The edge of the last Tab and where the pointer was.
    tab_edge: Option<(usize, usize, Pos2)>,
    /// Where the view was drawn last.
    rect: Option<Rect>,
}

impl App {
    pub fn new(domain: Domain, doc: Doc, out: PathBuf) -> Self {
        Self {
            domain,
            history: History::new(doc),
            out,
            tokens: Tokens::load(),
            tool: Tool::Quad,
            snap: SnapSettings {
                curve_corners: true,
                block_corners: true,
                curve_points: true,
                curves: true,
                radius: 12.0,
            },
            smart: true,
            cells: 8,
            corner_deg: crate::CORNER_DEG,
            colour: ColourMode::ByTie,
            shrink: false,
            fill: true,
            grid: false,
            centre: [0.0, 0.0],
            zoom: 100.0,
            fitted: false,
            picks: Vec::new(),
            drag: None,
            live: None,
            weld_onto: None,
            extrude_live: None,
            split_cache: None,
            selection: Selection::None,
            message: None,
            canvas_hovered: false,
            tab: false,
            tab_edge: None,
            rect: None,
        }
    }

    /// Where a point of the plane is on the screen.
    #[cfg(test)]
    pub fn screen_of(&self, p: P2) -> Option<Pos2> {
        self.rect.map(|r| self.to_screen(r, p))
    }

    fn cx(&self) -> Ctx<'_> {
        Ctx {
            curves: &self.domain.curves,
            frame: &self.domain.frame,
            cells: self.cells,
            smart: self.smart,
        }
    }

    fn to_screen(&self, rect: Rect, p: P2) -> Pos2 {
        let c = rect.center();
        pos2(
            c.x + ((p[0] - self.centre[0]) * self.zoom) as f32,
            c.y - ((p[1] - self.centre[1]) * self.zoom) as f32,
        )
    }

    fn to_world(&self, rect: Rect, s: Pos2) -> P2 {
        let c = rect.center();
        [
            self.centre[0] + f64::from(s.x - c.x) / self.zoom,
            self.centre[1] - f64::from(s.y - c.y) / self.zoom,
        ]
    }

    /// Show the curves and the blocking whole.
    pub fn fit(&mut self, rect: Rect) {
        let mut pts: Vec<P2> = self.domain.curves.iter().flat_map(|c| c.pts.iter().copied()).collect();
        let doc = self.history.doc();
        pts.extend(doc.tops().keys().map(|&v| doc.p2(&self.domain.frame, v)));
        let Some((lo, hi)) = bounds(&pts) else { return };
        self.centre = lerp(lo, hi, 0.5);
        let (w, h) = ((hi[0] - lo[0]).max(1e-9), (hi[1] - lo[1]).max(1e-9));
        self.zoom = 0.8 * (f64::from(rect.width()) / w).min(f64::from(rect.height()) / h);
    }

    /// Run an edit: a new step of the history, or the refusal as a message.
    fn commit(&mut self, result: Result<Doc, String>, done: &str) -> bool {
        match result {
            Ok(doc) => {
                self.history.push(doc);
                self.message = Some((done.to_string(), false));
                self.split_cache = None;
                true
            }
            Err(e) => {
                self.message = Some((format!("Refused: {e}"), true));
                false
            }
        }
    }

    pub fn undo(&mut self) {
        if self.history.undo() {
            self.after_history("Undone.");
        }
    }

    pub fn redo(&mut self) {
        if self.history.redo() {
            self.after_history("Redone.");
        }
    }

    fn after_history(&mut self, text: &str) {
        self.selection = Selection::None;
        self.picks.clear();
        self.split_cache = None;
        self.message = Some((text.into(), false));
    }

    pub fn save(&mut self) {
        let r = save(self.history.doc(), &self.cx(), &self.domain.source, &self.out);
        match r {
            Ok(()) => {
                self.history.mark_saved();
                let out = self.out.display();
                self.message = Some((format!("Saved {out}. Grid it with: kofl mesh {out} NEW_DIR"), false));
            }
            Err(e) => self.message = Some((format!("Not saved: {e}"), true)),
        }
    }

    /// Where a point lands with the snap targets as set.
    fn snap_at(&self, doc: &Doc, world: P2, free: bool, exclude: Option<usize>) -> Snap {
        let none = Snap {
            pos: world,
            tie: Tie::Free,
            corner: None,
            label: "free",
        };
        if free {
            return none;
        }
        let reach = f64::from(self.snap.radius) / self.zoom;
        let curves = &self.domain.curves;
        if self.snap.curve_corners {
            let best = curves
                .iter()
                .enumerate()
                .flat_map(|(ci, c)| c.corners.iter().map(move |&i| (ci, i, dist(c.pts[i], world))))
                .filter(|t| t.2 < reach)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((curve, point, _)) = best {
                return Snap {
                    pos: curves[curve].pts[point],
                    tie: Tie::Corner { curve, point },
                    corner: self.corner_at(doc, curves[curve].pts[point], exclude),
                    label: "curve corner",
                };
            }
        }
        if self.snap.block_corners {
            let best = doc
                .tops()
                .keys()
                .filter(|&&v| Some(v) != exclude)
                .map(|&v| (v, dist(doc.p2(&self.domain.frame, v), world)))
                .filter(|t| t.1 < reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((v, _)) = best {
                return Snap {
                    pos: doc.p2(&self.domain.frame, v),
                    tie: doc.tie(v),
                    corner: Some(v),
                    label: "block corner",
                };
            }
        }
        if self.snap.curve_points {
            let best = curves
                .iter()
                .enumerate()
                .map(|(ci, c)| {
                    let (i, d) = c.nearest_point(world);
                    (ci, i, d)
                })
                .filter(|t| t.2 < 0.6 * reach)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((curve, point, _)) = best {
                return Snap {
                    pos: curves[curve].pts[point],
                    tie: Tie::Point { curve, point },
                    corner: None,
                    label: "curve point",
                };
            }
        }
        if self.snap.curves {
            let best = curves
                .iter()
                .enumerate()
                .map(|(ci, c)| (ci, c.closest(world)))
                .filter(|t| t.1.2 < reach)
                .min_by(|a, b| a.1.2.total_cmp(&b.1.2));
            if let Some((curve, (s, pos, _))) = best {
                return Snap {
                    pos,
                    tie: Tie::Curve { curve, s },
                    corner: None,
                    label: "on the curve",
                };
            }
        }
        none
    }

    /// Keeps a corner that lies on a curve on that curve. `snap` is what the
    /// snap found; a corner of a block or of a curve in reach wins, and all
    /// of it with `keep_snap`. Else the corner goes to the foot of
    /// `reference` on its curve, found by a walk from the foot of `start`,
    /// and takes a corner in reach of that foot.
    fn on_its_curve(&self, doc: &Doc, v: usize, start: P2, reference: P2, snap: Snap, keep_snap: bool) -> Snap {
        let curves = &self.domain.curves;
        let Some((curve, _)) = doc.tie(v).on_curve(curves) else {
            return snap;
        };
        if keep_snap || snap.corner.is_some() || matches!(snap.tie, Tie::Corner { .. }) {
            return snap;
        }
        let c = &curves[curve];
        let (s, pos, _) = c.closest_near(c.closest(start).0, reference);
        let near = self.snap_at(doc, pos, false, Some(v));
        if near.corner.is_some() || matches!(near.tie, Tie::Corner { .. }) {
            return near;
        }
        Snap {
            pos,
            tie: Tie::Curve { curve, s },
            corner: None,
            label: "stays on its curve",
        }
    }

    fn corner_at(&self, doc: &Doc, p: P2, exclude: Option<usize>) -> Option<usize> {
        let tol = 0.5 / self.zoom;
        doc.tops()
            .keys()
            .copied()
            .find(|&v| Some(v) != exclude && dist(doc.p2(&self.domain.frame, v), p) < tol)
    }

    fn pick_of(snap: &Snap) -> Pick {
        snap.corner.map_or(Pick::New(snap.pos, snap.tie), Pick::Old)
    }

    fn hit_corner(&self, sc: &Scene, world: P2) -> Option<usize> {
        let reach = 10.0 / self.zoom;
        sc.pos
            .iter()
            .map(|(&v, &p)| (v, dist(p, world)))
            .filter(|t| t.1 < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|t| t.0)
    }

    /// The edge under the pointer and the fraction along it from its `a`.
    fn hit_edge(&self, sc: &Scene, world: P2, outer_only: bool) -> Option<(usize, usize, f64)> {
        let reach = 8.0 / self.zoom;
        sc.edges
            .iter()
            .filter(|e| !outer_only || sc.boundary.contains(&key(e.a, e.b)))
            .map(|e| (e, closest_on_polyline(&e.pts, world)))
            .filter(|t| t.1.2 < reach)
            .min_by(|a, b| a.1.2.total_cmp(&b.1.2))
            .map(|(e, c)| (e.a, e.b, c.0))
    }

    fn hit_block(&self, sc: &Scene, world: P2) -> Option<usize> {
        sc.sides.iter().position(|s| {
            let poly: Vec<P2> = s.iter().flat_map(|side| side[..side.len() - 1].iter().copied()).collect();
            inside(&poly, world)
        })
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // Keys go to a text box while one is in use, else to the editor.
        if ctx.text_edit_focused() {
            return;
        }
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if cmd {
            if pressed(Key::Z) {
                if shift { self.redo() } else { self.undo() }
            }
            if pressed(Key::S) {
                self.save();
            }
            return;
        }
        for (tool, k) in [
            (Tool::Select, Key::V),
            (Tool::Quad, Key::Q),
            (Tool::Extrude, Key::E),
            (Tool::Split, Key::S),
        ] {
            if pressed(k) {
                self.set_tool(tool);
            }
        }
        // The input hook takes Tab before egui moves the focus with it; a
        // host that does not call the hook (the test harness) hands it on.
        if self.canvas_hovered && pressed(Key::Tab) {
            self.tab = true;
        }
        if pressed(Key::C) {
            self.colour = self.colour.next();
        }
        if pressed(Key::G) {
            self.grid = !self.grid;
        }
        if pressed(Key::H) {
            self.shrink = !self.shrink;
        }
        if pressed(Key::B) {
            self.fill = !self.fill;
        }
        if pressed(Key::F) {
            self.fitted = false;
        }
        if pressed(Key::Escape) {
            self.picks.clear();
            self.selection = Selection::None;
            self.drag = None;
            self.live = None;
        }
        if pressed(Key::Backspace) || pressed(Key::Delete) {
            if !self.picks.is_empty() {
                self.picks.pop();
            } else if let Selection::Block(b) = self.selection {
                let r = delete_block(self.history.doc(), &self.cx(), b);
                if self.commit(r, "Block removed.") {
                    self.selection = Selection::None;
                }
            }
        }
        let step = i64::from(pressed(Key::Plus) || pressed(Key::Equals)) - i64::from(pressed(Key::Minus));
        if step != 0 {
            self.change_count(step);
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.picks.clear();
        self.split_cache = None;
    }

    fn change_count(&mut self, step: i64) {
        let Selection::Edge(a, b) = self.selection else {
            self.message = Some(("Select an edge first: + and - change the cell count of its chain.".into(), true));
            return;
        };
        let Some(n) = self.history.doc().count_of(a, b).or_else(|| self.history.doc().count_of(b, a)) else {
            return;
        };
        let m = (n as i64 + step).max(1) as usize;
        let r = set_count(self.history.doc(), &self.cx(), a, b, m);
        self.commit(r, &format!("{m} cells along this chain."));
    }

    fn cycle(&mut self, a: usize, b: usize) {
        let r = cycle_route(self.history.doc(), &self.cx(), a, b);
        let text = match &r {
            Ok((d, passed_over)) => {
                let way = match (d.route(a, b), resolve(d, &self.cx(), a, b)) {
                    (Route::Auto, Way::Follow { .. }) => "Edge: default rule (follows the curve, the shorter way).",
                    (Route::Auto, Way::Straight) => "Edge: default rule (straight here).",
                    (Route::Follow { .. }, _) => "Edge: follows the curve the other way round.",
                    (Route::Straight, _) => "Edge: straight.",
                };
                if *passed_over {
                    format!("{way} A way that would fold a block was passed over.")
                } else {
                    way.to_string()
                }
            }
            Err(_) => String::new(),
        };
        self.commit(r.map(|t| t.0), &text);
    }

    fn colour_of(&self, doc: &Doc, sc: &Scene, e: &EdgeView, focus: Option<usize>) -> Color32 {
        let t = &self.tokens;
        let k = key(e.a, e.b);
        match self.colour {
            ColourMode::One | ColourMode::PerBlock => t.c("edge_one"),
            ColourMode::PerEdge => t.nth("block", k.0 * 7 + k.1 * 5),
            ColourMode::ByTie => match e.way {
                Way::Follow { .. } => t.c("tie_follow"),
                Way::Straight if doc.tie(e.a) == Tie::Free || doc.tie(e.b) == Tie::Free => t.c("tie_free"),
                Way::Straight => t.c("tie_straight"),
            },
            ColourMode::ByChain => t.nth("block", sc.chains.get(&k).copied().unwrap_or(0)),
            ColourMode::ByDirection => {
                let Some(q) = focus.and_then(|b| sc.quads.get(b)) else {
                    return t.c("dim");
                };
                let chain = |a: usize, b: usize| sc.chains.get(&key(a, b));
                let mine = sc.chains.get(&k);
                if mine.is_some() && mine == chain(q[0], q[1]) {
                    t.c("dir_i")
                } else if mine.is_some() && mine == chain(q[0], q[3]) {
                    t.c("dir_j")
                } else {
                    t.c("dim")
                }
            }
        }
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if !self.fitted && rect.width() > 10.0 {
            self.fit(rect);
            self.fitted = true;
        }
        self.rect = Some(rect);
        let painter = ui.painter_at(rect);
        let hover = resp.hover_pos();
        self.canvas_hovered = hover.is_some();
        let (alt, scroll, pinch) = ui.input(|i| (i.modifiers.alt, i.smooth_scroll_delta.y, i.zoom_delta()));
        // Zoom about the pointer.
        if let Some(h) = hover {
            let factor = f64::from(pinch) * (f64::from(scroll) * 0.0025).exp();
            if (factor - 1.0).abs() > 1e-6 {
                let before = self.to_world(rect, h);
                self.zoom = (self.zoom * factor).clamp(1e-6, 1e12);
                let after = self.to_world(rect, h);
                self.centre = add(self.centre, sub(before, after));
            }
        }
        let world = hover.map(|h| self.to_world(rect, h));
        let base = self.history.doc().clone();
        let base_scene = scene(&base, &self.cx());

        // What the pointer is over, on the blocking as it stands.
        let over_corner = world.and_then(|w| self.hit_corner(&base_scene, w));
        let over_edge = world.and_then(|w| self.hit_edge(&base_scene, w, self.tool == Tool::Extrude));
        let over_block = world.and_then(|w| self.hit_block(&base_scene, w));

        // Presses and drags.
        let press = ui.input(|i| i.pointer.press_origin()).map(|p| self.to_world(rect, p));
        if resp.drag_started_by(PointerButton::Secondary) || resp.drag_started_by(PointerButton::Middle) {
            self.drag = Some(Drag::Pan);
        } else if resp.drag_started_by(PointerButton::Primary) {
            let at = press.or(world).unwrap_or(self.centre);
            let corner = self.hit_corner(&base_scene, at);
            let edge = self.hit_edge(&base_scene, at, true);
            self.drag = Some(match (self.tool, corner, edge) {
                (Tool::Select, Some(v), _) => {
                    self.selection = Selection::Corner(v);
                    Drag::Corner { v }
                }
                (Tool::Extrude, _, Some((a, b, _))) => Drag::Extrude { a, b, press: at },
                _ => Drag::Pan,
            });
        }
        if resp.dragged() {
            match self.drag {
                Some(Drag::Pan) => {
                    let d = resp.drag_delta();
                    self.centre = add(self.centre, [-f64::from(d.x) / self.zoom, f64::from(d.y) / self.zoom]);
                }
                Some(Drag::Corner { v }) => {
                    if let Some(w) = world {
                        // A corner on a curve slides on it; Alt lifts it off.
                        let from = base.p2(&self.domain.frame, v);
                        let found = self.snap_at(&base, w, alt, Some(v));
                        let s = self.on_its_curve(&base, v, from, w, found, alt || found.tie != Tie::Free);
                        self.weld_onto = s.corner;
                        let tie = if s.corner.is_some() { base.tie(v) } else { s.tie };
                        match move_corner(&base, &self.cx(), v, s.pos, tie) {
                            Ok(d) => {
                                self.live = Some(d);
                                self.message = None;
                            }
                            Err(e) => {
                                self.live = None;
                                self.message = Some((format!("Refused here: {e}"), true));
                            }
                        }
                    }
                }
                Some(Drag::Extrude { a, b, press }) => {
                    if let Some(w) = world {
                        let offset = sub(w, press);
                        // A new corner snaps to what is in reach of the edge
                        // moved as it is. Else the corner of an end on a
                        // curve stays on that curve: at the foot of the
                        // pointer where both ends are on curves, so a block
                        // grows squarely between two walls, and at the foot
                        // of the other new corner where that one is free.
                        let target = |v: usize| add(base.p2(&self.domain.frame, v), offset);
                        let walls = |v: usize| base.tie(v).on_curve(&self.domain.curves).is_some();
                        let far = |v: usize, other: usize| {
                            let reference = if walls(other) { w } else { target(other) };
                            self.on_its_curve(&base, v, target(v), reference, self.snap_at(&base, target(v), alt, None), alt)
                        };
                        self.extrude_live = Some([Self::pick_of(&far(a, b)), Self::pick_of(&far(b, a))]);
                    }
                }
                None => {}
            }
        }
        if resp.drag_stopped() {
            match self.drag.take() {
                Some(Drag::Corner { v }) => {
                    if let Some(onto) = self.weld_onto.take() {
                        let r = weld(&base, &self.cx(), v, onto);
                        if self.commit(r, "Corners welded.") {
                            self.selection = Selection::None;
                        }
                    } else if let Some(d) = self.live.take() {
                        self.commit(Ok(d), "Corner moved.");
                    }
                    self.live = None;
                }
                Some(Drag::Extrude { a, b, .. }) => {
                    if let Some([pa, pb]) = self.extrude_live.take() {
                        let r = add_quad(&base, &self.cx(), &[Pick::Old(a), Pick::Old(b), pb, pa]);
                        self.commit(r, "Block added from the edge.");
                    }
                }
                _ => {}
            }
        }

        // Clicks.
        let snap = world.map(|w| self.snap_at(&base, w, alt, None));
        if resp.clicked() {
            match self.tool {
                Tool::Select => {
                    self.selection = match (over_corner, over_edge, over_block) {
                        (Some(v), _, _) => Selection::Corner(v),
                        (_, Some((a, b, _)), _) => Selection::Edge(a, b),
                        (_, _, Some(b)) => Selection::Block(b),
                        _ => Selection::None,
                    };
                }
                Tool::Quad => {
                    if let Some(s) = snap {
                        self.picks.push(Self::pick_of(&s));
                        if let Ok(four) = <[Pick; 4]>::try_from(self.picks.clone()) {
                            let r = add_quad(&base, &self.cx(), &four);
                            if self.commit(r, "Block added.") {
                                self.picks.clear();
                            } else {
                                self.picks.pop();
                            }
                        }
                    }
                }
                Tool::Extrude => {
                    self.message = Some(("Extrude: press on an outer edge and drag away from the block.".into(), false));
                }
                Tool::Split => {
                    if let Some((_, Ok(d))) = self.split_cache.take() {
                        self.commit(Ok(d), "Split through the chain.");
                    } else if let Some((a, b, t)) = over_edge {
                        let r = split(&base, &self.cx(), a, b, t);
                        self.commit(r, "Split through the chain.");
                    }
                }
            }
        }

        // Tab steps the way of the edge under the pointer, else the selected
        // one. The edge leaves the pointer when its way changes, so Tab keeps
        // to the same edge until the pointer moves.
        if std::mem::take(&mut self.tab) {
            let kept = self
                .tab_edge
                .filter(|t| hover.is_some_and(|h| h.distance(t.2) < 3.0))
                .map(|t| (t.0, t.1));
            let target = kept.or(over_edge.map(|e| (e.0, e.1))).or(match self.selection {
                Selection::Edge(a, b) => Some((a, b)),
                _ => None,
            });
            match target {
                Some((a, b)) => {
                    self.cycle(a, b);
                    self.tab_edge = hover.map(|h| (a, b, h));
                }
                None => self.message = Some(("Tab: point at an edge, or select one, to change its way.".into(), true)),
            }
        }

        // The split that a click would make.
        let mut split_new: Option<Doc> = None;
        if self.tool == Tool::Split && self.drag.is_none() {
            if let Some((a, b, t)) = over_edge {
                match split_place(&base, a, b, t) {
                    Ok((_, _, at, _)) => {
                        let id = (a, b, at);
                        if self.split_cache.as_ref().map(|c| c.0) != Some(id) {
                            self.split_cache = Some((id, split(&base, &self.cx(), a, b, t)));
                        }
                        match &self.split_cache {
                            Some((_, Ok(d))) => split_new = Some(d.clone()),
                            Some((_, Err(e))) => self.message = Some((format!("No split here: {e}"), true)),
                            None => {}
                        }
                    }
                    Err(e) => {
                        self.split_cache = None;
                        self.message = Some((e, true));
                    }
                }
            } else {
                self.split_cache = None;
            }
        }

        // Paint: the blocking as it stands, or as the running drag shows it.
        let doc = self.live.clone().unwrap_or(base);
        let cx = self.cx();
        let sc = if self.live.is_some() { scene(&doc, &cx) } else { base_scene };
        let t = &self.tokens;
        let focus = match self.selection {
            Selection::Block(b) => Some(b),
            _ => over_block.or((!sc.quads.is_empty()).then_some(0)),
        };
        let line = |pts: &[P2], stroke: Stroke| Shape::line(pts.iter().map(|p| self.to_screen(rect, *p)).collect(), stroke);
        let shrunk = |sides: &[Vec<P2>; 4], pts: &[P2]| -> Vec<P2> {
            if !self.shrink {
                return pts.to_vec();
            }
            let c = centroid(sides);
            pts.iter().map(|p| lerp(*p, c, 0.12)).collect()
        };

        for c in &self.domain.curves {
            let mut pts = c.pts.clone();
            if c.closed {
                pts.push(c.pts[0]);
            }
            painter.add(line(&pts, Stroke::new(1.5, t.c("curve"))));
            for &i in &c.corners {
                let p = self.to_screen(rect, c.pts[i]);
                painter.rect_filled(Rect::from_center_size(p, vec2(5.0, 5.0)), 0.0, t.c("curve_corner"));
            }
        }

        for (b, sides) in sc.sides.iter().enumerate() {
            if self.fill {
                let nodes = tfi_nodes(&doc, &cx, b, 6, 6);
                let centre = centroid(sides);
                let mut mesh = egui::Mesh::default();
                let colour = t.nth("block", b).gamma_multiply(0.16);
                for row in &nodes {
                    for p in row {
                        let p = if self.shrink { lerp(*p, centre, 0.12) } else { *p };
                        mesh.colored_vertex(self.to_screen(rect, p), colour);
                    }
                }
                for i in 0..6u32 {
                    for j in 0..6u32 {
                        let n = |i: u32, j: u32| i * 7 + j;
                        mesh.add_triangle(n(i, j), n(i + 1, j), n(i + 1, j + 1));
                        mesh.add_triangle(n(i, j), n(i + 1, j + 1), n(i, j + 1));
                    }
                }
                painter.add(Shape::mesh(mesh));
            }
            if self.grid {
                for l in preview_grid(&doc, &cx, b) {
                    painter.add(line(&shrunk(sides, &l), Stroke::new(1.0, t.c("grid"))));
                }
            }
        }

        let per_block = self.colour == ColourMode::PerBlock;
        if self.shrink || per_block {
            // Every block draws its own four edges.
            let mut drawn: BTreeSet<(usize, usize)> = BTreeSet::new();
            for (b, sides) in sc.sides.iter().enumerate() {
                let q = sc.quads[b];
                for k in 0..4 {
                    let e = EdgeView {
                        a: q[k],
                        b: q[(k + 1) % 4],
                        pts: Vec::new(),
                        way: resolve(&doc, &cx, q[k], q[(k + 1) % 4]),
                    };
                    let colour = if per_block {
                        t.nth("block", b)
                    } else {
                        self.colour_of(&doc, &sc, &e, focus)
                    };
                    let pts = shrunk(sides, &sides[k]);
                    let stroke = Stroke::new(2.0, colour);
                    // A shared edge drawn a second time shows both blocks' colours as dashes.
                    if !drawn.insert(key(e.a, e.b)) && !self.shrink {
                        let screen: Vec<Pos2> = pts.iter().map(|p| self.to_screen(rect, *p)).collect();
                        painter.extend(Shape::dashed_line(&screen, stroke, 8.0, 8.0));
                    } else {
                        painter.add(line(&pts, stroke));
                    }
                }
            }
        } else {
            for e in &sc.edges {
                painter.add(line(&e.pts, Stroke::new(2.0, self.colour_of(&doc, &sc, e, focus))));
            }
        }
        if self.colour == ColourMode::ByChain {
            for e in &sc.edges {
                if let Some(n) = doc.count_of(e.a, e.b).or_else(|| doc.count_of(e.b, e.a)) {
                    let p = self.to_screen(rect, point_at_fraction(&e.pts, 0.5));
                    painter.text(p, Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), t.c("text"));
                }
            }
        }

        // The split preview: what is new in it.
        if let Some(d) = &split_new {
            let have = doc.edges();
            for (a, b) in d.edges() {
                if !have.contains(&(a, b)) && (have.iter().all(|e| e.0 != a && e.1 != a) || have.iter().all(|e| e.0 != b && e.1 != b)) {
                    let pts = edge_points(d, &cx, a, b);
                    let screen: Vec<Pos2> = pts.iter().map(|p| self.to_screen(rect, *p)).collect();
                    painter.extend(Shape::dashed_line(&screen, Stroke::new(2.0, t.c("accent")), 6.0, 4.0));
                }
            }
        }

        // Selection and hover.
        let mark_edge = |a: usize, b: usize, colour: Color32, width: f32| {
            sc.edges
                .iter()
                .find(|e| key(e.a, e.b) == key(a, b))
                .map(|e| line(&e.pts, Stroke::new(width, colour)))
        };
        match self.selection {
            Selection::Edge(a, b) => painter.extend(mark_edge(a, b, t.c("select"), 3.5)),
            Selection::Block(b) => {
                if let Some(sides) = sc.sides.get(b) {
                    for s in sides {
                        painter.add(line(&shrunk(sides, s), Stroke::new(3.0, t.c("select"))));
                    }
                }
            }
            _ => {}
        }
        if self.drag.is_none()
            && matches!(self.tool, Tool::Select | Tool::Extrude | Tool::Split)
            && over_corner.is_none()
            && let Some((a, b, _)) = over_edge
        {
            painter.extend(mark_edge(a, b, t.c("accent"), 3.0));
        }

        // Corners: the shape tells the tie.
        for (&v, &p) in &sc.pos {
            let s = self.to_screen(rect, p);
            let selected = self.selection == Selection::Corner(v);
            let colour = if selected || (over_corner == Some(v) && self.drag.is_none()) {
                t.c("select")
            } else {
                t.c("edge_one")
            };
            self.corner_mark(&painter, s, doc.tie(v), colour, 5.0);
        }

        // The quad under way.
        if self.tool == Tool::Quad && !self.picks.is_empty() {
            let mut pts: Vec<P2> = self
                .picks
                .iter()
                .map(|p| match *p {
                    Pick::Old(v) => doc.p2(&self.domain.frame, v),
                    Pick::New(q, _) => q,
                })
                .collect();
            if let Some(s) = snap {
                pts.push(s.pos);
            }
            if pts.len() > 2 {
                pts.push(pts[0]);
            }
            let screen: Vec<Pos2> = pts.iter().map(|p| self.to_screen(rect, *p)).collect();
            painter.extend(Shape::dashed_line(&screen, Stroke::new(1.5, t.c("accent")), 6.0, 4.0));
            for p in &self.picks {
                if let Pick::New(q, tie) = *p {
                    self.corner_mark(&painter, self.to_screen(rect, q), tie, t.c("accent"), 5.0);
                }
            }
        }

        // The block an extrude would make.
        if let (Some(Drag::Extrude { a, b, .. }), Some(far)) = (&self.drag, &self.extrude_live) {
            let at = |p: &Pick| match *p {
                Pick::Old(v) => doc.p2(&self.domain.frame, v),
                Pick::New(q, _) => q,
            };
            let ring = [
                doc.p2(&self.domain.frame, *a),
                doc.p2(&self.domain.frame, *b),
                at(&far[1]),
                at(&far[0]),
            ];
            let screen: Vec<Pos2> = (0..5).map(|k| self.to_screen(rect, ring[k % 4])).collect();
            painter.extend(Shape::dashed_line(&screen, Stroke::new(1.5, t.c("accent")), 6.0, 4.0));
            for p in far {
                if let Pick::New(q, tie) = *p {
                    self.corner_mark(&painter, self.to_screen(rect, q), tie, t.c("accent"), 5.0);
                }
            }
        }

        // The snap marker with the name of its target.
        let placing = self.tool == Tool::Quad || matches!(self.drag, Some(Drag::Corner { .. }));
        if let (true, Some(s)) = (placing && !matches!(self.drag, Some(Drag::Pan)), snap) {
            let s = match self.drag {
                Some(Drag::Corner { v }) => world.map_or(s, |w| self.snap_at(self.history.doc(), w, alt, Some(v))),
                _ => s,
            };
            let p = self.to_screen(rect, s.pos);
            painter.circle_stroke(p, 9.0, Stroke::new(1.5, t.c("accent")));
            let text = if s.corner.is_some() && matches!(self.drag, Some(Drag::Corner { .. })) {
                "weld to this corner"
            } else {
                s.label
            };
            painter.text(
                p + vec2(13.0, -13.0),
                Align2::LEFT_BOTTOM,
                text,
                FontId::proportional(12.0),
                t.c("accent"),
            );
        }
    }

    fn corner_mark(&self, painter: &egui::Painter, s: Pos2, tie: Tie, colour: Color32, r: f32) {
        match tie {
            Tie::Corner { .. } => {
                painter.rect_filled(Rect::from_center_size(s, vec2(2.0 * r, 2.0 * r)), 0.0, colour);
            }
            Tie::Curve { .. } => {
                let d = 1.35 * r;
                let pts = vec![pos2(s.x, s.y - d), pos2(s.x + d, s.y), pos2(s.x, s.y + d), pos2(s.x - d, s.y)];
                painter.add(Shape::convex_polygon(pts, colour, Stroke::NONE));
            }
            Tie::Point { .. } => {
                painter.circle_filled(s, r, colour);
            }
            Tie::Free => {
                painter.circle_filled(s, r, self.tokens.c("bg"));
                painter.circle_stroke(s, r, Stroke::new(1.8, colour));
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui) {
        let t_dim = self.tokens.c("text_dim");
        ui.add_space(6.0);
        ui.heading("Blocking prototype");
        ui.colored_label(t_dim, "Round 1: 2D. Throwaway, not the product.");
        ui.colored_label(t_dim, self.domain.source.clone());
        ui.separator();
        ui.strong("Tool");
        for (tool, name, k) in Tool::ALL {
            if ui.selectable_label(self.tool == tool, format!("{name}   ({k})")).clicked() {
                self.set_tool(tool);
            }
        }
        ui.separator();
        ui.strong("A new corner snaps to");
        ui.checkbox(&mut self.snap.curve_corners, "corners of a curve");
        ui.checkbox(&mut self.snap.block_corners, "corners of blocks");
        ui.checkbox(&mut self.snap.curve_points, "points of a curve (in 3D: triangle corners)");
        ui.checkbox(&mut self.snap.curves, "the curve");
        ui.add(egui::Slider::new(&mut self.snap.radius, 4.0..=30.0).text("reach, pixels"));
        let before = self.corner_deg;
        ui.add(egui::Slider::new(&mut self.corner_deg, 5.0..=90.0).text("corner from, degrees"));
        if before != self.corner_deg {
            for c in &mut self.domain.curves {
                c.find_corners(self.corner_deg);
            }
        }
        ui.separator();
        ui.strong("Edges");
        ui.checkbox(&mut self.smart, "follow the curve between two corners on it");
        ui.add(egui::Slider::new(&mut self.cells, 1..=40).text("cells on a new edge"));
        if let Selection::Edge(a, b) = self.selection {
            let doc = self.history.doc();
            let way = match (doc.route(a, b), resolve(doc, &self.cx(), a, b)) {
                (Route::Auto, Way::Follow { .. }) => "default rule: follows the curve",
                (Route::Auto, Way::Straight) => "default rule: straight",
                (Route::Follow { .. }, _) => "set: follows the curve",
                (Route::Straight, _) => "set: straight",
            };
            let n = doc.count_of(a, b).or_else(|| doc.count_of(b, a)).unwrap_or(0);
            ui.label(format!("Selected edge: {way}"));
            ui.horizontal(|ui| {
                ui.label(format!("{n} cells along its chain"));
                if ui.small_button("-").clicked() {
                    self.change_count(-1);
                }
                if ui.small_button("+").clicked() {
                    self.change_count(1);
                }
            });
            if ui.button("Next way (Tab)").clicked() {
                self.cycle(a, b);
            }
        } else {
            ui.colored_label(
                t_dim,
                "Tab on an edge: other way round, straight, default. Select an edge for + and -.",
            );
        }
        ui.separator();
        ui.strong("Display");
        egui::ComboBox::from_label("edge colours (C)")
            .selected_text(self.colour.name())
            .show_ui(ui, |ui| {
                for m in ColourMode::ALL {
                    ui.selectable_value(&mut self.colour, m, m.name());
                }
            });
        self.legend(ui);
        ui.checkbox(&mut self.shrink, "shrink blocks, so each shows its own edges (H)");
        ui.checkbox(&mut self.fill, "tint blocks (B)");
        ui.checkbox(&mut self.grid, "grid picture (G)");
        ui.separator();
        ui.strong("Check (KoflCraft's own, after every edit)");
        let doc = self.history.doc();
        if doc.file.blocks.is_empty() {
            ui.colored_label(t_dim, "No block yet.");
        } else {
            let cells: usize = doc.file.blocks.iter().map(|b| b.cells[0] * b.cells[1]).sum();
            let free = doc.tops().keys().filter(|v| doc.tie(**v) == Tie::Free).count();
            ui.colored_label(
                self.tokens.c("ok"),
                format!(
                    "Passed: {} blocks, {} cells, {} corners",
                    doc.file.blocks.len(),
                    cells,
                    doc.tops().len()
                ),
            );
            ui.colored_label(t_dim, format!("{free} corners are free (not on a curve)."));
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(self.history.can_undo(), egui::Button::new("Undo")).clicked() {
                self.undo();
            }
            if ui.add_enabled(self.history.can_redo(), egui::Button::new("Redo")).clicked() {
                self.redo();
            }
            let label = if self.history.unsaved() { "Save *" } else { "Save" };
            if ui.button(label).clicked() {
                self.save();
            }
            if ui.button("Fit (F)").clicked() {
                self.fitted = false;
            }
        });
        ui.colored_label(t_dim, format!("Saves to {}", self.out.display()));
    }

    fn legend(&self, ui: &mut Ui) {
        let t = &self.tokens;
        let rows: Vec<(Color32, &str)> = match self.colour {
            ColourMode::ByTie => vec![
                (t.c("tie_follow"), "follows a curve"),
                (t.c("tie_straight"), "straight, both ends on curves"),
                (t.c("tie_free"), "straight, an end is free"),
            ],
            ColourMode::ByDirection => vec![
                (t.c("dir_i"), "first direction of the block"),
                (t.c("dir_j"), "second direction"),
                (t.c("dim"), "other chains"),
            ],
            ColourMode::ByChain => vec![(t.c("text_dim"), "a colour per chain, the number is its cells")],
            ColourMode::PerBlock => vec![(t.c("text_dim"), "shared edges dashed in both colours")],
            _ => Vec::new(),
        };
        for (c, text) in rows {
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 10.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.5, c));
                ui.colored_label(t.c("text_dim"), text);
            });
        }
        ui.horizontal(|ui| {
            for (tie, text) in [
                (Tie::Corner { curve: 0, point: 0 }, "fixed"),
                (Tie::Curve { curve: 0, s: 0.0 }, "on curve"),
                (Tie::Point { curve: 0, point: 0 }, "curve point"),
                (Tie::Free, "free"),
            ] {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                self.corner_mark(ui.painter(), r.center(), tie, t.c("edge_one"), 4.0);
                ui.colored_label(t.c("text_dim"), text);
            }
        });
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| match &self.message {
            Some((text, true)) => {
                ui.colored_label(self.tokens.c("problem"), text);
            }
            Some((text, false)) => {
                ui.label(text);
            }
            None => {
                ui.colored_label(self.tokens.c("text_dim"), self.tool.hint());
            }
        });
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Tab steps an edge's way while the pointer is in the view; outside
        // it, Tab moves the keyboard focus as everywhere.
        if self.canvas_hovered {
            let is_tab = |e: &egui::Event| matches!(e, egui::Event::Key { key: Key::Tab, .. });
            self.tab |= raw.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    }
                )
            });
            raw.events.retain(|e| !is_tab(e));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        let panel = egui::Frame::NONE.fill(self.tokens.c("panel")).inner_margin(10.0);
        egui::Panel::right("blocking").exact_size(330.0).frame(panel).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.panel(ui));
        });
        egui::Panel::bottom("status")
            .exact_size(28.0)
            .frame(panel)
            .show(ui, |ui| self.status(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.tokens.c("bg")))
            .show(ui, |ui| self.canvas(ui));
    }
}
