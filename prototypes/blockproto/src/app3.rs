//! The window of the 3D round: the geometry drawn see-through by
//! MurmelCraft's own session and renderer, moved with MurmelCraft's camera
//! and mouse bindings, and the blocking drawn over it with depth cues.
//! Five tools (corners, section, extrude, split, move), snapping with a
//! marker that names the target, a work plane that cuts the geometry for
//! corners inside, colour modes and a panel with every switch.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

use egui::{Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use murmel_engine::navigation::{Action, Button, Mods, Navigation};
use murmel_engine::session::Session;
use murmel_engine::{Camera, Clip, ClipMode, MeshLook};
use murmel_render::{MeshRenderer, View};

use crate::blocks4::{Cover, Motion, connected, copy_blocks, cover, least_side, ogrid};
use crate::model3::{
    Ctx3, Doc3, Grow, HEX_EDGES, History3, Joint, Pick3, Route3, Scene3, Tie3, Way3, add_hex_by_corners, add_via, block_on_face, connect,
    cycle_route3, delete_block3, extrude, face_patch, front_of, grow_kind, key, mean_side, move_corner3, refused_by_check, remove_via,
    resolve3, ring_normal, ring_order, save3, scene3, section_ring, set_count3, split3, sweep_start, tie_at, weld_faces, weld3,
};
use crate::surf::{Line3, Surf, V3, add3, at_fraction3, cross3, dist3, dot3, len3, lerp3, mean3, mul3, polyline_len3, sub3, unit3};
use crate::tokens::Tokens;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool3 {
    Corners,
    Section,
    Extrude,
    /// Bridge two faces, fill a corner between two, or weld two (round 3).
    Connect,
    /// Pick blocks, then put an O-grid into them, mirror or copy them
    /// (round 4).
    Blocks,
    Split,
    Move,
}

/// What the Blocks tool does with the picked blocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlocksDo {
    OGrid,
    Mirror,
    Copy,
}

/// What the Blocks tool last worked out: for which choice, on which
/// blocking, and what came of it.
type BlocksMade = (BlocksKey, Doc3, Result<Doc3, String>);

/// What a result of the Blocks tool was made from.
#[derive(Clone, PartialEq)]
struct BlocksKey {
    picked: BTreeSet<usize>,
    what: BlocksDo,
    ring_share: f64,
    ring_cells: usize,
    copy_by: V3,
    plane: Option<(V3, V3)>,
    cells: usize,
    smart: bool,
    lenient: bool,
}

impl Tool3 {
    pub const ALL: [(Tool3, &'static str, &'static str); 7] = [
        (Tool3::Corners, "Corners", "Q"),
        (Tool3::Section, "Section", "X"),
        (Tool3::Extrude, "Extrude", "E"),
        (Tool3::Connect, "Connect", "B"),
        (Tool3::Blocks, "Blocks", "O"),
        (Tool3::Split, "Split", "S"),
        (Tool3::Move, "Move", "V"),
    ];

    fn hint(self) -> &'static str {
        match self {
            Tool3::Corners => {
                "Click four corners of a face, then drag the face to pull a block from it, or click four more corners. P: work plane for corners inside."
            }
            Tool3::Section => {
                "Point at the wall of a duct: the section through that point shows. Click to take it as a face, then drag the face along the duct."
            }
            Tool3::Extrude => {
                "Drag an outside face of a block. Across a duct it is swept along it. Shift: the whole front. Alt: straight, as it is."
            }
            Tool3::Connect => {
                "Click an outside face, then a second: a block bridges them, or fills the corner between two that share an edge. Shift + click the second: the first is welded onto it."
            }
            Tool3::Blocks => {
                "Click blocks to pick them (Shift + click: all that hang together). The panel says what is done with them: an O-grid, a mirror image, a copy. It shows at once; Enter applies it."
            }
            Tool3::Split => "Click an edge: its chain of blocks is split there, at the nearest cell border.",
            Tool3::Move => {
                "Drag a corner: it slides on its line or on the wall (Alt lifts it off or ties it); drop it on another corner to weld. Tab: next way of the edge. Shift+click on an edge: must-pass point."
            }
        }
    }
}

/// How block edges are coloured (decision card 12).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Colour3 {
    ByTie,
    PerBlock,
    One,
    ByChain,
}

impl Colour3 {
    pub const ALL: [Colour3; 4] = [Colour3::ByTie, Colour3::PerBlock, Colour3::One, Colour3::ByChain];

    fn name(self) -> &'static str {
        match self {
            Colour3::ByTie => "by what the edge is tied to",
            Colour3::PerBlock => "a colour per block",
            Colour3::One => "all the same",
            Colour3::ByChain => "by chain (shared cell count)",
        }
    }
    fn next(self) -> Self {
        let k = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(k + 1) % Self::ALL.len()]
    }
}

/// The depth cues and the looks of the block layer (cards 13 to 15).
pub struct Cues {
    /// What lies behind a wall is dimmed and dashed.
    pub hidden: bool,
    /// Far edges are fainter and thinner.
    pub fade: bool,
    /// A near edge keeps a gap to the edges behind it.
    pub halo: bool,
    /// The view rocks a little while the pointer rests.
    pub rock_idle: bool,
    /// Block faces on the wall are tinted.
    pub tint: bool,
    /// The other outside faces are shown as flat panes.
    pub flat_faces: bool,
    /// How opaque the geometry is.
    pub opacity: f32,
    /// Every block is drawn drawn in towards its middle by this part, so
    /// that blocks that share a face stand apart (0: off).
    pub shrink: f32,
    /// Only the selected block and the blocks that share a face with it
    /// are drawn in full; the others are ghosts.
    pub focus: bool,
}

pub struct Snap3Settings {
    pub line_corners: bool,
    pub block_corners: bool,
    pub triangle_corners: bool,
    pub lines: bool,
    pub radius: f32,
}

/// Where a click would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap3 {
    pub pos: V3,
    pub tie: Tie3,
    /// The block corner there, if it is one.
    pub old: Option<usize>,
    pub kind: &'static str,
}

impl Snap3 {
    fn pick(&self) -> Pick3 {
        self.old.map_or(Pick3::New(self.pos, self.tie), Pick3::Old)
    }
}

/// The work plane: a clip plane of the geometry on which corners inside
/// are placed (decision card 10). The normal points to the part cut away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkPlane {
    pub on: bool,
    pub origin: V3,
    pub normal: V3,
}

impl WorkPlane {
    fn cuts(&self, p: V3) -> bool {
        self.on && dot3(sub3(p, self.origin), self.normal) > 0.0
    }
    fn hit(&self, o: V3, d: V3) -> Option<V3> {
        let down = dot3(d, self.normal);
        if !self.on || down.abs() < 1e-12 {
            return None;
        }
        let t = dot3(sub3(self.origin, o), self.normal) / down;
        (t > 0.0).then(|| add3(o, mul3(d, t)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selection3 {
    None,
    Corner(usize),
    Edge(usize, usize),
    Block(usize),
}

/// What a block grows from.
#[derive(Clone)]
enum Lower {
    Faces(Vec<[usize; 4]>),
    Pending([Pick3; 4]),
}

/// What the pointer is over: a corner, an edge (its two corners), a face
/// (its four corners).
type Over = (Option<usize>, Option<(usize, usize)>, Option<[usize; 4]>);
/// A run of an edge in front of the walls: its mean depth, its points on
/// the screen, and colour and width of each piece.
type Run = (f64, Vec<Pos2>, Vec<(Color32, f32)>);

struct GrowDrag {
    lower: Lower,
    /// The line the pointer is read against: the duct's centre line for a
    /// sweep, the face's normal else; signed distance and point.
    line: Vec<(f64, V3)>,
    /// The face's middle and normal when the line is that straight normal:
    /// the pointer's ray is then met in space, which holds for a line
    /// that runs past the eye too.
    straight: Option<(V3, V3)>,
    /// Where the press was along it.
    press: f64,
    press_at: Pos2,
    /// Length per pixel for a face that looks at the viewer, signed so
    /// that the pointer's way up pulls the face towards the viewer.
    per_pixel: f64,
    kind: &'static str,
    rigid: bool,
    side: f64,
}

enum Drag3 {
    Navigate(Action, Option<V3>),
    Corner { v: usize },
    Grow(Box<GrowDrag>),
}

struct Gpu3 {
    renderer: MeshRenderer,
    texture: Option<(egui::TextureId, [u32; 2])>,
    last: Option<String>,
}

/// The view of one frame: MurmelCraft's camera and the rectangle.
struct Eye {
    cam: Camera,
    rect: Rect,
    aspect: f64,
    at: V3,
    fwd: V3,
    ortho: bool,
    project: Box<dyn Fn([f64; 3]) -> Option<[f64; 2]>>,
}

impl Eye {
    fn screen(&self, p: V3) -> Option<Pos2> {
        let c = self.rect.center();
        (self.project)(p).map(|n| {
            pos2(
                c.x + n[0] as f32 * 0.5 * self.rect.width(),
                c.y - n[1] as f32 * 0.5 * self.rect.height(),
            )
        })
    }
    fn ndc(&self, s: Pos2) -> [f64; 2] {
        let c = self.rect.center();
        [
            f64::from((s.x - c.x) / (0.5 * self.rect.width())),
            f64::from((c.y - s.y) / (0.5 * self.rect.height())),
        ]
    }
    fn ray(&self, s: Pos2) -> (V3, V3) {
        let (o, d) = self.cam.ray(self.ndc(s), self.aspect);
        (o.to_array(), d.to_array())
    }
    fn depth(&self, p: V3) -> f64 {
        dot3(sub3(p, self.at), self.fwd)
    }
    /// The length one pixel shows at the depth of `p`.
    fn per_pixel(&self, p: V3) -> f64 {
        let at_target = 2.0 * self.cam.half_height() / f64::from(self.rect.height());
        if self.ortho {
            at_target
        } else {
            at_target * (self.depth(p) / self.cam.distance).max(1e-9)
        }
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn glass(c: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * alpha.clamp(0.0, 1.0)) as u8)
}

/// The closest point of the screen polyline `pts` to `s`: segment, share
/// along it and distance.
fn nearest_on_screen(pts: &[Option<Pos2>], s: Pos2) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for i in 0..pts.len().saturating_sub(1) {
        let (Some(a), Some(b)) = (pts[i], pts[i + 1]) else { continue };
        let d = b - a;
        let l2 = d.length_sq();
        let t = if l2 > 0.0 { ((s - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let dist = (a + d * t).distance(s);
        if best.is_none_or(|b| dist < b.2) {
            best = Some((i, t, dist));
        }
    }
    best
}

/// Of targets within reach of the pointer (pixels away, depth), the
/// nearest on the screen; where others are nearly as near, the one in
/// front: two things at one place on the screen are told apart by depth.
fn front_most(targets: &[(f32, f64)]) -> Option<usize> {
    let nearest = targets.iter().map(|t| t.0).fold(f32::INFINITY, f32::min);
    (0..targets.len())
        .filter(|&k| targets[k].0 < nearest + 4.0)
        .min_by(|&a, &b| targets[a].1.total_cmp(&targets[b].1))
}

fn inside_quad(q: &[Pos2; 4], s: Pos2) -> bool {
    let mut inside = false;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        if (a.y > s.y) != (b.y > s.y) && a.x + (b.x - a.x) * (s.y - a.y) / (b.y - a.y) > s.x {
            inside = !inside;
        }
    }
    inside
}

/// The points of a polyline with its long pieces cut up, so that depth
/// cues can change along it.
fn fine(pts: &[V3], step: f64) -> Vec<V3> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let n = ((dist3(w[0], w[1]) / step).ceil() as usize).clamp(1, 12);
        for k in 1..=n {
            out.push(lerp3(w[0], w[1], k as f64 / n as f64));
        }
    }
    out
}

pub struct App3 {
    session: Session,
    pub surf: Surf,
    /// The STL's name beside the topology file, and what the panel shows.
    surface: String,
    pub history: History3,
    pub out: PathBuf,
    tokens: Tokens,
    gpu: Option<Gpu3>,
    /// What the last frame took, in milliseconds: the whole view, and of
    /// that the geometry's picture when it was drawn anew (round 4).
    pub frame_ms: [f64; 2],
    pub tool: Tool3,
    pub snap: Snap3Settings,
    pub smart: bool,
    pub cells: usize,
    pub colour: Colour3,
    pub cues: Cues,
    pub plane: WorkPlane,
    /// The corners clicked so far; four make a face that can be pulled.
    pub picks: Vec<Pick3>,
    /// The first face of the Connect tool.
    pub connect_from: Option<[usize; 4]>,
    /// A new corner on the wall is put this far inside it (0: on it).
    pub inset: f64,
    /// The blocks picked with the Blocks tool, and what is done with them.
    pub picked: BTreeSet<usize>,
    pub blocks_do: BlocksDo,
    /// The depth of an O-grid's ring as a share of the picked blocks'
    /// shortest side, and the cells through it.
    pub ring_share: f64,
    pub ring_cells: usize,
    pub copy_by: V3,
    blocks_made: RefCell<Option<BlocksMade>>,
    /// A step that KoflCraft's check refuses is kept all the same.
    pub lenient: bool,
    /// What the check says against the blocking as it is.
    pub refused: Option<String>,
    /// The wall's triangles are coloured by the block that covers them.
    pub cover_on: bool,
    pub cover: Option<Cover>,
    /// The surface's patches before the cover coloured them.
    plain: Option<(Vec<murmel_mesh::Patch>, Vec<u32>)>,
    drag: Option<Drag3>,
    live: Option<Doc3>,
    weld_onto: Option<usize>,
    pub selection: Selection3,
    pub message: Option<(String, bool)>,
    hovered: bool,
    tab: bool,
    tab_edge: Option<(usize, usize, Pos2)>,
    fitted: bool,
    rect: Option<Rect>,
    scene: RefCell<Option<(Doc3, bool, Rc<Scene3>)>>,
    /// When the pointer or a key last did something, and since when the
    /// view rocks.
    active_at: f64,
    rock_from: Option<f64>,
    /// A fixed rock angle in degrees, for pictures.
    pub rock_fixed: Option<f64>,
    saved: Doc3,
    /// Where the work plane cuts the surface, and where sharp lines pass it.
    plane_loops: Vec<Line3>,
    plane_marks: Vec<(usize, f64, V3)>,
    plane_shown: Option<WorkPlane>,
    /// The last frame's view, for tests.
    last_view: Option<(Camera, [f64; 3], f64)>,
}

impl App3 {
    /// The window on the surface `surf`, read from the STL file `stl`
    /// that lies in the folder of `out`.
    pub fn new(surf: Surf, stl: &std::path::Path, doc: Doc3, out: PathBuf) -> Result<Self, String> {
        let mut session = Session::new(murmel_engine::theme::Tokens::builtin()?);
        session.navigation = Navigation::platform_default(cfg!(target_os = "macos"));
        session.open(stl).map_err(|e| format!("{}: {e:?}", stl.display()))?;
        // Decision card 13: the geometry is see-through at 35 %.
        session.display.geometry.look = MeshLook::SeeThrough;
        session.display.geometry.switched = true;
        session.display.geometry.opacity = 0.35;
        session.redraw();
        let centre = surf.centre;
        Ok(Self {
            session,
            surf,
            surface: stl.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            history: History3::new(doc.clone()),
            out,
            tokens: Tokens::load(),
            gpu: None,
            frame_ms: [0.0; 2],
            tool: Tool3::Corners,
            snap: Snap3Settings {
                line_corners: true,
                block_corners: true,
                triangle_corners: true,
                lines: true,
                radius: 12.0,
            },
            smart: true,
            cells: 6,
            colour: Colour3::ByTie,
            cues: Cues {
                hidden: true,
                fade: true,
                halo: true,
                rock_idle: true,
                tint: true,
                flat_faces: false,
                opacity: 0.35,
                shrink: 0.0,
                focus: false,
            },
            plane: WorkPlane {
                on: false,
                origin: centre,
                normal: [0.0, 0.0, 1.0],
            },
            picks: Vec::new(),
            connect_from: None,
            inset: 0.0,
            picked: BTreeSet::new(),
            blocks_do: BlocksDo::OGrid,
            ring_share: 0.15,
            ring_cells: 4,
            copy_by: [0.0; 3],
            blocks_made: RefCell::new(None),
            lenient: false,
            refused: None,
            cover_on: false,
            cover: None,
            plain: None,
            drag: None,
            live: None,
            weld_onto: None,
            selection: Selection3::None,
            message: None,
            hovered: false,
            tab: false,
            tab_edge: None,
            fitted: false,
            rect: None,
            scene: RefCell::new(None),
            active_at: 0.0,
            rock_from: None,
            rock_fixed: None,
            saved: doc,
            plane_loops: Vec::new(),
            plane_marks: Vec::new(),
            plane_shown: None,
            last_view: None,
        })
    }

    fn cx(&self) -> Ctx3<'_> {
        Ctx3 {
            surf: &self.surf,
            cells: self.cells,
            smart: self.smart,
            lenient: self.lenient,
        }
    }

    /// Where a point is on the screen, as the last frame drew it.
    #[cfg(test)]
    pub fn screen_of(&self, p: V3) -> Option<Pos2> {
        let (cam, origin, radius) = self.last_view.as_ref()?;
        let rect = self.rect?;
        let n = cam.project(*origin, *radius, f64::from(rect.width() / rect.height()), p)?;
        let c = rect.center();
        Some(pos2(
            c.x + n[0] as f32 * 0.5 * rect.width(),
            c.y - n[1] as f32 * 0.5 * rect.height(),
        ))
    }

    /// Turn the view to yaw and pitch in degrees, and fit it.
    #[cfg(test)]
    pub fn look_from(&mut self, yaw: f64, pitch: f64) {
        self.session.camera.yaw_deg = yaw;
        self.session.camera.pitch_deg = pitch;
        self.fitted = false;
    }

    /// Looks at `target` from nearer by, for pictures; after the view was
    /// fitted.
    #[cfg(test)]
    pub fn close_up(&mut self, target: V3, factor: f64) {
        self.session.camera.target = target;
        self.session.camera.distance *= factor;
    }

    /// Sets how opaque the geometry is, as the panel's slider does.
    #[cfg(test)]
    pub fn set_opacity(&mut self, opacity: f32) {
        self.cues.opacity = opacity;
        self.session.display.geometry.opacity = opacity;
        self.session.redraw();
    }

    fn scene_of(&self, doc: &Doc3) -> Rc<Scene3> {
        if let Some((d, smart, s)) = &*self.scene.borrow()
            && d == doc
            && *smart == self.smart
        {
            return s.clone();
        }
        let s = Rc::new(scene3(doc, &self.cx()));
        *self.scene.borrow_mut() = Some((doc.clone(), self.smart, s.clone()));
        s
    }

    fn commit(&mut self, result: Result<Doc3, String>, done: &str) -> bool {
        match result {
            Ok(doc) => {
                self.history.push(doc);
                self.message = Some((done.to_string(), false));
                self.after_change();
                true
            }
            Err(e) => {
                self.message = Some((format!("Refused: {e}"), true));
                false
            }
        }
    }

    /// What the Connect tool makes of two outside faces, and how it is
    /// named: the first welded onto the second, or a block between them.
    fn join(&self, base: &Doc3, from: [usize; 4], to: [usize; 4], weld: bool) -> (Result<Doc3, String>, &'static str) {
        let cx = self.cx();
        if weld {
            return (weld_faces(base, &cx, from, to), "Faces welded: the two blocks share the face.");
        }
        match connect(base, &cx, from, to) {
            Ok((doc, Joint::Bridge)) => (Ok(doc), "Bridged: a block between the two faces."),
            Ok((doc, Joint::Corner)) => (Ok(doc), "Corner filled: a block between two faces that share an edge."),
            Err(e) => (Err(e), ""),
        }
    }

    /// A corner the pointer found on the wall, put inside the wall by the
    /// set distance: along the wall's normal, to the side where the
    /// normal meets the wall again (the inside of a duct).
    fn inset_of(&self, s: Snap3) -> Snap3 {
        if self.inset <= 0.0 || s.old.is_some() || !matches!(s.tie, Tie3::Wall | Tie3::Vertex { .. }) {
            return s;
        }
        let (_, tri, _) = self.surf.closest(s.pos);
        let n = self.surf.normal(tri);
        let eps = 1e-6 * self.surf.diag;
        let reach = |d: V3| self.surf.ray(add3(s.pos, mul3(d, eps)), d).map(|h| h.0);
        let inwards = match (reach(n), reach(mul3(n, -1.0))) {
            (Some(a), Some(b)) => {
                if a <= b {
                    n
                } else {
                    mul3(n, -1.0)
                }
            }
            (Some(_), None) => n,
            _ => mul3(n, -1.0),
        };
        Snap3 {
            pos: add3(s.pos, mul3(inwards, self.inset)),
            tie: Tie3::Free,
            old: None,
            kind: "inside the wall",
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
        self.selection = Selection3::None;
        self.picks.clear();
        self.connect_from = None;
        self.picked.clear();
        self.message = Some((text.into(), false));
        self.after_change();
    }

    /// The blocking changed: what the check says against it when steps it
    /// refuses are kept, and the cover of the wall when that is shown.
    fn after_change(&mut self) {
        self.refused = if self.lenient { refused_by_check(self.history.doc()) } else { None };
        if let (Some(why), Some((text, problem))) = (&self.refused, &mut self.message) {
            *text = format!(
                "{text} Kept, though KoflCraft's check refuses it: {}",
                why.split(';').next().unwrap_or(why)
            );
            *problem = true;
        }
        if self.cover_on {
            self.refresh_cover();
        }
    }

    /// Whether steps that the check refuses are kept.
    pub fn set_lenient(&mut self, on: bool) {
        self.lenient = on;
        self.refused = if on { refused_by_check(self.history.doc()) } else { None };
    }

    /// What the Blocks tool makes of the picked blocks, and how it is
    /// named.
    fn blocks_result(&self, base: &Doc3) -> Option<(Result<Doc3, String>, &'static str)> {
        if self.picked.is_empty() {
            return None;
        }
        let said = match self.blocks_do {
            BlocksDo::OGrid => "O-grid put into the picked blocks.",
            BlocksDo::Mirror => "Picked blocks mirrored at the work plane.",
            BlocksDo::Copy => "Picked blocks copied.",
        };
        let key = BlocksKey {
            picked: self.picked.clone(),
            what: self.blocks_do,
            ring_share: self.ring_share,
            ring_cells: self.ring_cells,
            copy_by: self.copy_by,
            plane: self.plane.on.then_some((self.plane.origin, self.plane.normal)),
            cells: self.cells,
            smart: self.smart,
            lenient: self.lenient,
        };
        if let Some((k, d, r)) = &*self.blocks_made.borrow()
            && *k == key
            && d == base
        {
            return Some((r.clone(), said));
        }
        let cx = self.cx();
        let r = match (self.blocks_do, key.plane) {
            (BlocksDo::OGrid, _) => {
                let depth = self.ring_share * least_side(base, &self.picked);
                ogrid(base, &cx, &self.picked, depth, self.ring_cells)
            }
            (BlocksDo::Mirror, Some((origin, normal))) => copy_blocks(base, &cx, &self.picked, Motion::Mirror { origin, normal }),
            (BlocksDo::Mirror, None) => Err("The mirror is the work plane: switch it on with P and put it where the mirror is.".into()),
            (BlocksDo::Copy, _) => copy_blocks(base, &cx, &self.picked, Motion::Shift { by: self.copy_by }),
        };
        *self.blocks_made.borrow_mut() = Some((key, base.clone(), r.clone()));
        Some((r, said))
    }

    /// Does what the Blocks tool shows.
    pub fn apply_blocks(&mut self) {
        let base = self.history.doc().clone();
        match self.blocks_result(&base) {
            Some((r, said)) => {
                if self.commit(r, said) {
                    self.picked.clear();
                }
            }
            None => {
                self.message = Some((
                    "Pick blocks first: click a block, Shift + click takes all that hang together.".into(),
                    true,
                ))
            }
        }
    }

    /// Picks a block or lets it go again; `all`: with every block that
    /// hangs together with it.
    pub fn pick_block(&mut self, block: usize, all: bool) {
        let doc = self.history.doc();
        let which = if all {
            connected(doc, block)
        } else {
            [block].into_iter().collect()
        };
        if self.picked.contains(&block) {
            self.picked.retain(|b| !which.contains(b));
        } else {
            self.picked.extend(which);
        }
        self.message = None;
    }

    /// Colours the wall's triangles by the block that covers them, or
    /// takes the colours off again.
    pub fn set_cover(&mut self, on: bool) {
        self.cover_on = on;
        self.refresh_cover();
    }

    fn refresh_cover(&mut self) {
        let doc = self.history.doc().clone();
        let found = self.cover_on.then(|| cover(&doc, &self.cx()));
        if let Err(e) = self.colour_wall(found.as_ref()) {
            self.message = Some((format!("The cover cannot be shown: {e}"), true));
        }
        self.cover = found;
    }

    /// The cover as patches of the surface in MurmelCraft's own session:
    /// one patch per block that covers triangles and one for the rest. The
    /// renderer then draws each triangle in its patch's colour.
    fn colour_wall(&mut self, cover: Option<&Cover>) -> Result<(), String> {
        use murmel_engine::Item;
        let told = |e: murmel_mesh::MeshError| format!("{e:?}");
        let editor = self.session.patch_editor().map_err(told)?;
        let before = editor.table.clone();
        let facets = before.facet_patch.len();
        let plain = self
            .plain
            .get_or_insert_with(|| (before.patches.clone(), (*before.facet_patch).clone()))
            .clone();
        let mut colours: Vec<Option<Color32>> = Vec::new();
        let (patches, facet_patch) = match cover {
            None => plain,
            Some(c) => {
                if self.surf.source.iter().any(|&f| f as usize >= facets) {
                    return Err("the surface in the view is not the one the blocks lie on".into());
                }
                let role = murmel_mesh::PatchRole::Wall;
                let mut patches = vec![murmel_engine::patches::patch("not-covered", role)];
                colours.push(None);
                let mut of_block: HashMap<u32, u32> = HashMap::new();
                let mut facet_patch = vec![0u32; facets];
                for (t, b) in c.block.iter().enumerate() {
                    let Some(b) = *b else { continue };
                    let k = *of_block.entry(b).or_insert_with(|| {
                        patches.push(murmel_engine::patches::patch(&format!("block-{b}"), role));
                        colours.push(Some(self.tokens.nth("block", b as usize)));
                        patches.len() as u32 - 1
                    });
                    facet_patch[self.surf.source[t] as usize] = k;
                }
                (patches, facet_patch)
            }
        };
        // The table drops a patch no triangle is in: the colours go by name.
        let named: HashMap<String, Option<Color32>> = patches.iter().map(|p| p.name.clone()).zip(colours).collect();
        let editor = self.session.patch_editor().map_err(told)?;
        if editor.table.patches != patches || *editor.table.facet_patch != facet_patch {
            editor.load(patches, facet_patch).map_err(told)?;
            self.session.show_patches(&before);
        }
        let Some((table, _)) = self.session.patch_table() else {
            return Ok(());
        };
        let d = &mut self.session.display;
        d.colors.retain(|item, _| !matches!(item, Item::Patch(_)));
        d.color_off.retain(|item| !matches!(item, Item::Patch(_)));
        for (k, patch) in table.patches.iter().enumerate() {
            let item = Item::Patch(k as u32);
            match named.get(&patch.name) {
                Some(Some(c)) => {
                    d.colors.insert(item, murmel_engine::Rgb([c.r(), c.g(), c.b()]));
                }
                // What no block covers, and the surface without a cover,
                // keep the plain colour of the geometry.
                _ => {
                    d.color_off.insert(item);
                }
            }
        }
        self.session.redraw();
        Ok(())
    }

    pub fn save(&mut self) {
        match save3(self.history.doc(), &self.cx(), &self.surface, &self.out) {
            Ok(()) => {
                self.saved = self.history.doc().clone();
                self.message = Some((format!("Saved {} (KoflCraft: kofl mesh on it).", self.out.display()), false));
            }
            Err(e) => self.message = Some((format!("Not saved: {e}"), true)),
        }
    }

    pub fn set_tool(&mut self, tool: Tool3) {
        self.tool = tool;
        self.picks.clear();
        self.connect_from = None;
        self.picked.clear();
        self.message = None;
    }

    /// Switch the work plane on at `origin`, facing the viewer along the
    /// axis nearest the view, or off.
    pub fn set_plane(&mut self, on: bool, origin: Option<V3>) {
        self.plane.on = on;
        if on {
            let to_eye = self.session.camera.to_eye().to_array();
            let axis = (0..3).max_by(|&a, &b| to_eye[a].abs().total_cmp(&to_eye[b].abs())).unwrap_or(2);
            let mut n = [0.0; 3];
            n[axis] = to_eye[axis].signum();
            self.plane.normal = n;
            if let Some(o) = origin {
                self.plane.origin = o;
            }
        }
        self.apply_plane();
    }

    pub fn set_plane_axis(&mut self, axis: usize) {
        let to_eye = self.session.camera.to_eye().to_array();
        let mut n = [0.0; 3];
        n[axis] = if to_eye[axis] < 0.0 { -1.0 } else { 1.0 };
        self.plane.normal = n;
        self.apply_plane();
    }

    pub fn move_plane(&mut self, by: f64) {
        self.plane.origin = add3(self.plane.origin, mul3(self.plane.normal, by));
        self.apply_plane();
    }

    /// The plane as a clip plane of MurmelCraft's session, and its cut.
    fn apply_plane(&mut self) {
        if self.plane_shown == Some(self.plane) {
            return;
        }
        self.plane_shown = Some(self.plane);
        self.session.display.clips.clear();
        self.plane_loops.clear();
        self.plane_marks.clear();
        if self.plane.on {
            self.session.display.clips.push(Clip {
                origin: self.plane.origin,
                normal: self.plane.normal,
                mode: ClipMode::Flat,
                enabled: true,
                targets: Default::default(),
            });
            self.plane_loops = self.surf.cut(self.plane.origin, self.plane.normal);
            for (l, line) in self.surf.lines.iter().enumerate() {
                let h: Vec<f64> = line
                    .pts
                    .iter()
                    .map(|&p| dot3(sub3(p, self.plane.origin), self.plane.normal))
                    .collect();
                for i in 0..line.n_seg() {
                    let (a, b) = (h[i], h[(i + 1) % h.len()]);
                    if (a > 0.0) != (b > 0.0) {
                        let t = a / (a - b);
                        let s = line.s_of(i) + t * (line.s_of(i + 1) - line.s_of(i));
                        self.plane_marks.push((l, s, lerp3(line.pts[i], line.pts[(i + 1) % h.len()], t)));
                    }
                }
            }
        }
        self.session.redraw();
    }

    fn fit(&mut self, aspect: f64) {
        if let Some(bounds) = self.session.drawn().and_then(|d| d.surface.bounds) {
            self.session.camera.fit(&bounds, aspect);
        }
    }

    /// Whether a wall lies between the eye and `p`.
    fn hidden(&self, eye: &Eye, p: V3) -> bool {
        let (o, d, len) = if eye.ortho {
            let back = 4.0 * self.surf.diag + eye.depth(p).abs();
            (sub3(p, mul3(eye.fwd, back)), eye.fwd, back)
        } else {
            let v = sub3(p, eye.at);
            (eye.at, unit3(v), len3(v))
        };
        let eps = 2e-3 * self.surf.diag;
        let mut from = 0.0;
        for _ in 0..8 {
            let Some((t, _)) = self.surf.ray(add3(o, mul3(d, from)), d) else {
                return false;
            };
            let at = from + t;
            if at >= len - eps {
                return false;
            }
            if self.plane.cuts(add3(o, mul3(d, at))) {
                from = at + eps;
                continue;
            }
            return true;
        }
        false
    }

    /// The point of the wall under the pointer and its triangle:
    /// MurmelCraft's own pick on what it draws, so the clip plane counts.
    fn wall_under(&self, eye: &Eye, s: Pos2) -> Option<(V3, usize)> {
        let drawn = self.session.drawn()?;
        if let Some(hit) = murmel_engine::pick::pick(drawn.surface, &eye.cam, eye.ndc(s), eye.aspect) {
            let (q, tri, off) = self.surf.closest(hit.point);
            if off < 1e-3 * self.surf.diag && !self.plane.cuts(q) {
                return Some((q, tri));
            }
        }
        // Past what the plane cuts away, on our own triangles.
        let (o, d) = eye.ray(s);
        let o = if eye.ortho { sub3(o, mul3(d, 4.0 * self.surf.diag)) } else { o };
        let eps = 1e-6 * self.surf.diag;
        let mut from = 0.0;
        for _ in 0..8 {
            let (t, tri) = self.surf.ray(add3(o, mul3(d, from)), d)?;
            let p = add3(o, mul3(d, from + t));
            if !self.plane.cuts(p) {
                return Some((p, tri));
            }
            from += t + eps;
        }
        None
    }

    /// The block corner under the pointer.
    fn corner_under(&self, eye: &Eye, doc: &Doc3, s: Pos2, exclude: Option<usize>) -> Option<usize> {
        let near: Vec<(usize, f32, f64)> = doc
            .corners()
            .into_iter()
            .filter(|v| Some(*v) != exclude)
            .filter_map(|v| eye.screen(doc.p(v)).map(|q| (v, q.distance(s), eye.depth(doc.p(v)))))
            .filter(|t| t.1 < self.snap.radius)
            .collect();
        front_most(&near.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>()).map(|k| near[k].0)
    }

    /// The point of a sharp line under the pointer: line, arc length and
    /// point. Of two lines at one place on the screen, the one in front.
    fn line_under(&self, eye: &Eye, s: Pos2, only: Option<usize>, reach: f32) -> Option<(usize, f64, V3)> {
        let mut found: Vec<(usize, f64, V3, f32, f64)> = Vec::new();
        for (l, line) in self.surf.lines.iter().enumerate().filter(|(l, _)| only.is_none_or(|o| o == *l)) {
            let n = line.pts.len();
            let screen: Vec<Option<Pos2>> = line.pts.iter().map(|&p| eye.screen(p)).collect();
            for i in 0..line.n_seg() {
                let j = (i + 1) % n;
                let (Some(a), Some(b)) = (screen[i], screen[j]) else { continue };
                let d = b - a;
                let l2 = d.length_sq();
                let t = if l2 > 0.0 { ((s - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let off = (a + d * t).distance(s);
                if off < reach {
                    let p = lerp3(line.pts[i], line.pts[j], f64::from(t));
                    if !self.plane.cuts(p) {
                        found.push((
                            l,
                            line.s_of(i) + f64::from(t) * dist3(line.pts[i], line.pts[j]),
                            p,
                            off,
                            eye.depth(p),
                        ));
                    }
                }
            }
        }
        let front = front_most(&found.iter().map(|f| (f.3, f.4)).collect::<Vec<_>>())?;
        // The nearest point of the piece in front, not of what lies behind it.
        let layer = 3.0 * f64::from(reach) * eye.per_pixel(found[front].2);
        let depth = found[front].4;
        found
            .into_iter()
            .filter(|f| (f.4 - depth).abs() < layer)
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|f| (f.0, f.1, f.2))
    }

    /// The edge under the pointer: its ends and the share along it.
    fn edge_under(&self, eye: &Eye, scene: &Scene3, s: Pos2) -> Option<(usize, usize, f64)> {
        let mut best: Option<(usize, usize, f64, f32)> = None;
        for e in &scene.edges {
            let screen: Vec<Option<Pos2>> = e.pts.iter().map(|&p| eye.screen(p)).collect();
            let Some((i, t, d)) = nearest_on_screen(&screen, s) else { continue };
            if d < 0.7 * self.snap.radius && best.is_none_or(|b| d < b.3) {
                let before = polyline_len3(&e.pts[..=i]) + f64::from(t) * dist3(e.pts[i], e.pts[i + 1]);
                best = Some((e.a, e.b, before / polyline_len3(&e.pts).max(1e-30), d));
            }
        }
        best.map(|b| (b.0, b.1, b.2))
    }

    /// The outside face under the pointer, the nearest one: its ring and
    /// block. `open_only` leaves the faces on the wall out.
    fn face_under(&self, eye: &Eye, doc: &Doc3, scene: &Scene3, s: Pos2, open_only: bool) -> Option<([usize; 4], usize)> {
        scene
            .faces
            .iter()
            .filter(|f| !(open_only && f.wall))
            .filter_map(|f| {
                let q = [
                    eye.screen(doc.p(f.ring[0]))?,
                    eye.screen(doc.p(f.ring[1]))?,
                    eye.screen(doc.p(f.ring[2]))?,
                    eye.screen(doc.p(f.ring[3]))?,
                ];
                inside_quad(&q, s).then(|| (f.ring, f.block, eye.depth(mean3(&f.ring.map(|v| doc.p(v))))))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|t| (t.0, t.1))
    }

    fn pick_pos(doc: &Doc3, pick: Pick3) -> V3 {
        match pick {
            Pick3::Old(v) => doc.p(v),
            Pick3::New(p, _) => p,
        }
    }

    fn pending(&self, doc: &Doc3) -> Option<[V3; 4]> {
        (self.picks.len() == 4).then(|| [0, 1, 2, 3].map(|k| Self::pick_pos(doc, self.picks[k])))
    }

    fn on_pending(&self, eye: &Eye, doc: &Doc3, s: Pos2) -> bool {
        self.pending(doc).is_some_and(|q| {
            let screen = q.map(|p| eye.screen(p));
            screen.iter().all(Option::is_some) && inside_quad(&screen.map(|p| p.unwrap_or_default()), s)
        })
    }

    /// Where a click at `s` lands: the snap targets in their order (line
    /// corner, block corner, triangle corner, line, wall; decision card
    /// 7), then the work plane, then nothing.
    fn snap_at(&self, eye: &Eye, doc: &Doc3, s: Pos2, exclude: Option<usize>, plain: bool) -> Option<Snap3> {
        let reach = self.snap.radius;
        let near = |p: V3| eye.screen(p).map(|q| q.distance(s)).filter(|d| *d < reach);
        let wall = self.wall_under(eye, s);
        if !plain {
            if self.snap.line_corners {
                let near: Vec<(u32, f32, f64)> = self
                    .surf
                    .line_corners
                    .iter()
                    .map(|&v| (v, self.surf.pts[v as usize]))
                    .filter(|t| !self.plane.cuts(t.1))
                    .filter_map(|(v, p)| near(p).map(|d| (v, d, eye.depth(p))))
                    .collect();
                if let Some(k) = front_most(&near.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>())
                    && !self.hidden(eye, self.surf.pts[near[k].0 as usize])
                {
                    let v = near[k].0;
                    return Some(Snap3 {
                        pos: self.surf.pts[v as usize],
                        tie: Tie3::Fixed { v },
                        old: self.corner_at(doc, self.surf.pts[v as usize], exclude),
                        kind: "line corner",
                    });
                }
            }
            if self.snap.block_corners
                && let Some(v) = self.corner_under(eye, doc, s, exclude)
            {
                return Some(Snap3 {
                    pos: doc.p(v),
                    tie: doc.tie(v),
                    old: Some(v),
                    kind: "block corner",
                });
            }
            if let Some(&(line, at, p)) = self
                .plane_marks
                .iter()
                .filter(|m| near(m.2).is_some())
                .min_by(|a, b| near(a.2).unwrap_or(0.0).total_cmp(&near(b.2).unwrap_or(0.0)))
            {
                return Some(Snap3 {
                    pos: p,
                    tie: Tie3::Line { line, s: at },
                    old: None,
                    kind: "line on the work plane",
                });
            }
            let line = if self.snap.lines {
                self.line_under(eye, s, None, reach).filter(|l| !self.hidden(eye, l.2))
            } else {
                None
            };
            // A triangle corner of the wall under the pointer, unless a
            // sharp line lies in front of that wall.
            let behind_line = |hit: V3| line.is_some_and(|l| eye.depth(l.2) < eye.depth(hit) - 2e-3 * self.surf.diag);
            if self.snap.triangle_corners
                && let Some((hit, tri)) = wall
                && !behind_line(hit)
            {
                let best = self.surf.tris[tri]
                    .iter()
                    .filter_map(|&v| eye.screen(self.surf.pts[v as usize]).map(|q| (v, q.distance(s))))
                    .filter(|t| t.1 < 0.6 * reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((v, _)) = best {
                    let p = self.surf.pts[v as usize];
                    let (q, tie) = crate::model3::tie_at(&self.surf, p, 1e-6 * self.surf.diag);
                    return Some(Snap3 {
                        pos: q,
                        tie: if tie == Tie3::Wall { Tie3::Vertex { v } } else { tie },
                        old: None,
                        kind: "triangle corner",
                    });
                }
            }
            if let Some((line, at, p)) = line {
                return Some(Snap3 {
                    pos: p,
                    tie: Tie3::Line { line, s: at },
                    old: None,
                    kind: "line",
                });
            }
        }
        // The work plane: its outline is the wall, its inside is free.
        if self.plane.on {
            let (o, d) = eye.ray(s);
            if let Some(p) = self.plane.hit(o, d) {
                let outline = self.plane_loops.iter().map(|l| l.closest(p)).min_by(|a, b| a.2.total_cmp(&b.2));
                if let Some((_, q, _)) = outline.filter(|c| near(c.1).is_some() && !plain) {
                    return Some(Snap3 {
                        pos: q,
                        tie: Tie3::Wall,
                        old: None,
                        kind: "wall on the work plane",
                    });
                }
                if self.inside_on_plane(p) {
                    return Some(Snap3 {
                        pos: p,
                        tie: Tie3::Free,
                        old: None,
                        kind: "work plane",
                    });
                }
            }
        }
        wall.map(|(p, _)| Snap3 {
            pos: p,
            tie: Tie3::Wall,
            old: None,
            kind: "wall",
        })
    }

    /// Whether a point of the work plane lies inside the geometry: along
    /// some line in the plane it has a wall on both sides, an odd number
    /// of times each (a duct cut lengthwise has no closed outline).
    fn inside_on_plane(&self, p: V3) -> bool {
        let (u, v) = crate::surf::basis3(self.plane.normal);
        let flat = |q: V3| [dot3(sub3(q, p), u), dot3(sub3(q, p), v)];
        (0..4).any(|k| {
            let a = std::f64::consts::FRAC_PI_4 * f64::from(k) + 0.1;
            let (dx, dy) = (a.cos(), a.sin());
            let (mut ahead, mut behind) = (0, 0);
            for l in &self.plane_loops {
                let n = l.pts.len();
                for i in 0..l.n_seg() {
                    let (q0, q1) = (flat(l.pts[i]), flat(l.pts[(i + 1) % n]));
                    // Across the line through the point, and where along it.
                    let (s0, s1) = (q0[0] * dy - q0[1] * dx, q1[0] * dy - q1[1] * dx);
                    if (s0 > 0.0) != (s1 > 0.0) {
                        let t = s0 / (s0 - s1);
                        let along = (q0[0] + t * (q1[0] - q0[0])) * dx + (q0[1] + t * (q1[1] - q0[1])) * dy;
                        if along > 0.0 { ahead += 1 } else { behind += 1 }
                    }
                }
            }
            ahead % 2 == 1 && behind % 2 == 1
        })
    }

    fn corner_at(&self, doc: &Doc3, p: V3, exclude: Option<usize>) -> Option<usize> {
        let tol = 1e-6 * self.surf.diag;
        doc.corners().into_iter().find(|&v| Some(v) != exclude && dist3(doc.p(v), p) < tol)
    }

    /// The section the Section tool shows at the pointer: on the work
    /// plane when it is on, else the shortest section through the point.
    fn section_under(&self, eye: &Eye, s: Pos2) -> Option<[(V3, Tie3); 4]> {
        let (p, tri) = self.wall_under(eye, s)?;
        let cx = self.cx();
        if self.plane.on {
            return section_ring(&cx, self.plane.origin, self.plane.normal, p);
        }
        let n = self.surf.duct_normal(p, tri)?;
        section_ring(&cx, p, n, p)
    }

    /// The line a growing face is read against, both ways from the face.
    fn grow_line(&self, centre: V3, normal: V3, side: f64, sweep: bool) -> Vec<(f64, V3)> {
        let cx = self.cx();
        let n = unit3(normal);
        let start = if sweep { sweep_start(&cx, centre, n) } else { None };
        let Some(c0) = start else {
            return (-40..=40)
                .map(|k| f64::from(k) * 0.5 * side)
                .map(|d| (d, add3(centre, mul3(n, d))))
                .collect();
        };
        let step = 0.25 * side;
        let mut out = vec![(0.0, c0)];
        for dir in [1.0, -1.0] {
            let (mut c, mut m) = (c0, n);
            for k in 1..=60 {
                let (c1, m1) = self.surf.march(c, m, dir * step);
                if dist3(c1, c) < 0.3 * step {
                    break;
                }
                out.push((dir * f64::from(k) * step, c1));
                (c, m) = (c1, m1);
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// Where along a grow line the pointer is: on a straight normal the
    /// point of the line nearest the pointer's ray, on a duct's centre line
    /// the nearest place of its picture.
    fn along_line(eye: &Eye, line: &[(f64, V3)], straight: Option<(V3, V3)>, s: Pos2) -> Option<f64> {
        if let Some((c, n)) = straight {
            let (o, d) = eye.ray(s);
            let w = sub3(c, o);
            let (b, e) = (dot3(n, d), dot3(d, d));
            let det = b * b - e;
            if det.abs() < 1e-12 {
                return None;
            }
            let u = (b * dot3(n, w) - dot3(d, w)) / det;
            return Some(b * u - dot3(n, w));
        }
        let screen: Vec<Option<Pos2>> = line.iter().map(|l| eye.screen(l.1)).collect();
        let (i, t, _) = nearest_on_screen(&screen, s)?;
        Some(line[i].0 + f64::from(t) * (line[i + 1].0 - line[i].0))
    }

    /// Whether a grow line runs at the viewer where the drag began: it then
    /// has no length on the screen to read the pointer against.
    fn line_at_viewer(eye: &Eye, line: &[(f64, V3)], press: Pos2) -> bool {
        let Some(i) = line.iter().position(|l| l.0 >= 0.0) else {
            return true;
        };
        let (a, b) = (line[i.saturating_sub(1)].1, line[(i + 1).min(line.len() - 1)].1);
        let (t, d) = (unit3(sub3(b, a)), unit3(eye.ray(press).1));
        len3(cross3(t, d)) < 0.15
    }

    fn start_grow(&self, eye: &Eye, doc: &Doc3, lower: Lower, rigid: bool, press: Pos2) -> Option<GrowDrag> {
        let cx = self.cx();
        let rings: Vec<[(V3, Tie3); 4]> = match &lower {
            Lower::Faces(r) => r.iter().map(|r| r.map(|v| (doc.p(v), doc.tie(v)))).collect(),
            Lower::Pending(p) => vec![p.map(|k| match k {
                Pick3::Old(v) => (doc.p(v), doc.tie(v)),
                Pick3::New(q, t) => (q, t),
            })],
        };
        let first = rings.first()?;
        let middles: Vec<V3> = rings.iter().map(|r| mean3(&r.map(|c| c.0))).collect();
        let centre = mean3(&middles);
        let normal = unit3(rings.iter().fold([0.0; 3], |s, r| add3(s, ring_normal(&r.map(|c| c.0)))));
        let side = rings.iter().map(|r| mean_side(&r.map(|c| c.0))).sum::<f64>() / rings.len() as f64;
        let kind = if rings.len() > 1 {
            if !rigid && sweep_start(&cx, centre, normal).is_some() {
                "Swept"
            } else {
                "Moved straight"
            }
        } else {
            match grow_kind(&cx, first, normal, side, rigid) {
                Grow::Pull => "Pulled off the wall",
                Grow::Sweep(_) => "Swept",
                Grow::Rigid => "Moved straight",
            }
        };
        let line = self.grow_line(centre, normal, side, kind == "Swept");
        let straight = (kind != "Swept" || sweep_start(&cx, centre, normal).is_none()).then(|| (centre, unit3(normal)));
        let press_s = Self::along_line(eye, &line, straight, press).unwrap_or(0.0);
        Some(GrowDrag {
            lower,
            line,
            straight,
            press: press_s,
            press_at: press,
            per_pixel: eye.per_pixel(centre) * if dot3(normal, eye.fwd) > 0.0 { -1.0 } else { 1.0 },
            kind,
            rigid,
            side,
        })
    }

    /// The blocking with the block or blocks a grow drag makes at `s`.
    fn grown(&self, eye: &Eye, doc: &Doc3, g: &GrowDrag, s: Pos2) -> (f64, Result<Doc3, String>) {
        // A face that looks at the viewer has no line on the screen: it is
        // pulled by the pointer's way up and down.
        let flat = Self::line_at_viewer(eye, &g.line, g.press_at);
        let distance = if flat {
            f64::from(g.press_at.y - s.y) * g.per_pixel
        } else {
            Self::along_line(eye, &g.line, g.straight, s).unwrap_or(g.press) - g.press
        };
        if distance.abs() < 0.02 * g.side {
            return (distance, Err("Drag further.".into()));
        }
        let cx = self.cx();
        let r = match &g.lower {
            Lower::Faces(rings) => extrude(doc, &cx, rings, distance, g.rigid),
            Lower::Pending(picks) => block_on_face(doc, &cx, picks, distance, g.rigid),
        };
        (distance, r)
    }

    /// Where a dragged corner goes: on its line or on the wall, or free.
    fn corner_target(&self, eye: &Eye, doc: &Doc3, v: usize, s: Pos2, alt: bool) -> Option<Snap3> {
        let tie = doc.tie(v);
        let free_move = |plane_first: bool| {
            let (o, d) = eye.ray(s);
            let p = doc.p(v);
            let on_work = self.plane.on && dot3(sub3(p, self.plane.origin), self.plane.normal).abs() < 1e-6 * self.surf.diag;
            let pos = if plane_first && on_work {
                self.plane.hit(o, d)?
            } else {
                // The plane through the corner that faces the viewer.
                let down = dot3(d, eye.fwd);
                if down.abs() < 1e-12 {
                    return None;
                }
                add3(o, mul3(d, dot3(sub3(p, o), eye.fwd) / down))
            };
            Some(Snap3 {
                pos,
                tie: Tie3::Free,
                old: None,
                kind: "free",
            })
        };
        let onto = self.snap.block_corners.then(|| self.corner_under(eye, doc, s, Some(v))).flatten();
        if let Some(w) = onto {
            return Some(Snap3 {
                pos: doc.p(w),
                tie: doc.tie(v),
                old: Some(w),
                kind: "weld",
            });
        }
        match (tie.on_surface(), alt) {
            // Lifted off the surface.
            (true, true) => free_move(false),
            (false, false) => free_move(true),
            // A free corner asked onto the surface.
            (false, true) => self.snap_at(eye, doc, s, Some(v), false),
            (true, false) => {
                let found = self.snap_at(eye, doc, s, Some(v), false);
                if let (Tie3::Line { line, .. }, Some(f)) = (tie, found)
                    && f.kind != "line corner"
                    && !matches!(f.tie, Tie3::Line { line: l, .. } if l == line)
                {
                    // It stays on its own line: the point of that line
                    // under the pointer.
                    if let Some((line, at, p)) = self.line_under(eye, s, Some(line), 6.0 * self.snap.radius) {
                        return Some(Snap3 {
                            pos: p,
                            tie: Tie3::Line { line, s: at },
                            old: None,
                            kind: "line",
                        });
                    }
                }
                found.filter(|f| f.tie != Tie3::Free)
            }
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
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
            (Tool3::Corners, Key::Q),
            (Tool3::Section, Key::X),
            (Tool3::Extrude, Key::E),
            (Tool3::Split, Key::S),
            (Tool3::Move, Key::V),
            (Tool3::Connect, Key::B),
            (Tool3::Blocks, Key::O),
        ] {
            if pressed(k) {
                self.set_tool(tool);
            }
        }
        if self.hovered && pressed(Key::Tab) {
            self.tab = true;
        }
        if self.tool == Tool3::Blocks && pressed(Key::Enter) {
            self.apply_blocks();
        }
        if pressed(Key::C) {
            self.colour = self.colour.next();
        }
        if pressed(Key::F) {
            self.fitted = false;
        }
        if pressed(Key::H) {
            self.cues.shrink = if self.cues.shrink > 0.0 { 0.0 } else { 0.12 };
        }
        if pressed(Key::G) {
            self.cues.focus = !self.cues.focus;
            if self.cues.focus && !matches!(self.selection, Selection3::Block(_)) {
                self.message = Some((
                    "Focus is on: click a face with the Move tool, and all but that block and its neighbours become ghosts.".into(),
                    false,
                ));
            }
        }
        if pressed(Key::P) {
            // Handled in the view, which knows what is under the pointer.
            self.message = None;
        }
        let step = 0.02 * self.surf.diag * if shift { 0.1 } else { 1.0 };
        if self.plane.on {
            if pressed(Key::ArrowUp) {
                self.move_plane(step);
            }
            if pressed(Key::ArrowDown) {
                self.move_plane(-step);
            }
        }
        if pressed(Key::Escape) {
            self.picks.clear();
            self.connect_from = None;
            self.picked.clear();
            self.selection = Selection3::None;
            self.drag = None;
            self.live = None;
        }
        if pressed(Key::Backspace) || pressed(Key::Delete) {
            if !self.picks.is_empty() {
                if self.picks.len() == 4 {
                    self.picks.clear()
                } else {
                    self.picks.pop();
                }
            } else {
                match self.selection {
                    Selection3::Block(b) => {
                        let r = delete_block3(self.history.doc(), &self.cx(), b);
                        if self.commit(r, "Block removed.") {
                            self.selection = Selection3::None;
                        }
                    }
                    Selection3::Edge(a, b) => {
                        let r = remove_via(self.history.doc(), &self.cx(), a, b);
                        self.commit(r, "Must-pass point removed.");
                    }
                    _ => {}
                }
            }
        }
        let count = i64::from(pressed(Key::Plus) || pressed(Key::Equals)) - i64::from(pressed(Key::Minus));
        if count != 0 {
            self.change_count(count);
        }
    }

    fn change_count(&mut self, step: i64) {
        let Selection3::Edge(a, b) = self.selection else {
            self.message = Some((
                "Select an edge first (Move tool, click it): + and - change the cell count of its chain.".into(),
                true,
            ));
            return;
        };
        let Some(n) = self.history.doc().count_of(a, b) else { return };
        let cells = (n as i64 + step).max(1) as usize;
        let r = set_count3(self.history.doc(), &self.cx(), a, b, cells);
        self.commit(r, &format!("{cells} cells along this chain."));
    }

    fn cycle(&mut self, a: usize, b: usize) {
        match cycle_route3(self.history.doc(), &self.cx(), a, b) {
            Ok((doc, passed)) => {
                let (lo, hi) = key(a, b);
                let text = match (doc.route(lo, hi), resolve3(&doc, &self.cx(), lo, hi)) {
                    (Route3::Auto, _) => "Edge: default rule again.",
                    (_, Way3::Straight) => "Edge: straight.",
                    (_, Way3::Wall) => "Edge: on the wall.",
                    (_, Way3::Line { .. }) => "Edge: along the line.",
                    (_, Way3::Through) => "Edge: through its points.",
                };
                let text = if passed {
                    format!("{text} (A way that would fold a block was passed over.)")
                } else {
                    text.to_string()
                };
                self.history.push(doc);
                self.message = Some((text, false));
            }
            Err(e) => self.message = Some((format!("Refused: {e}"), true)),
        }
    }

    fn edge_colour(&self, doc: &Doc3, e: &crate::model3::EdgeView3, chains: &std::collections::BTreeMap<(usize, usize), usize>) -> Color32 {
        let t = &self.tokens;
        match self.colour {
            Colour3::One => t.c("edge_one"),
            Colour3::ByTie => match e.way {
                Way3::Line { .. } => t.c("tie_follow"),
                Way3::Wall => t.c("tie_wall"),
                Way3::Straight if doc.tie(e.a).on_surface() && doc.tie(e.b).on_surface() => t.c("tie_straight"),
                Way3::Straight | Way3::Through => t.c("tie_free"),
            },
            Colour3::PerBlock => t.nth("block", doc.edge_blocks(e.a, e.b).first().map_or(0, |b| b.0)),
            Colour3::ByChain => t.nth("block", chains.get(&key(e.a, e.b)).copied().unwrap_or(0)),
        }
    }

    fn corner_mark(&self, painter: &egui::Painter, s: Pos2, tie: Tie3, colour: Color32, r: f32) {
        match tie {
            Tie3::Fixed { .. } => {
                painter.rect_filled(Rect::from_center_size(s, vec2(2.0 * r, 2.0 * r)), 0.0, colour);
            }
            Tie3::Line { .. } => {
                let d = 1.35 * r;
                painter.add(Shape::convex_polygon(
                    vec![pos2(s.x, s.y - d), pos2(s.x + d, s.y), pos2(s.x, s.y + d), pos2(s.x - d, s.y)],
                    colour,
                    Stroke::NONE,
                ));
            }
            Tie3::Vertex { .. } => {
                let d = 1.4 * r;
                painter.add(Shape::convex_polygon(
                    vec![pos2(s.x, s.y - d), pos2(s.x + d, s.y + 0.8 * d), pos2(s.x - d, s.y + 0.8 * d)],
                    colour,
                    Stroke::NONE,
                ));
            }
            Tie3::Wall => {
                painter.circle_filled(s, r, colour);
            }
            Tie3::Free => {
                painter.circle_filled(s, r, self.tokens.c("bg"));
                painter.circle_stroke(s, r, Stroke::new(1.8, colour));
            }
        }
    }

    /// MurmelCraft's renderer draws the geometry into a texture; the view
    /// shows it under the block layer.
    fn draw_geometry(&mut self, ui: &Ui, frame: &eframe::Frame, rect: Rect, cam: &Camera) {
        let painter = ui.painter_at(rect);
        let palette = self.session.tokens.palette(true).clone();
        let Some(rs) = frame.wgpu_render_state() else {
            painter.rect_filled(rect, 0.0, self.tokens.c("bg"));
            return;
        };
        let g = self.gpu.get_or_insert_with(|| Gpu3 {
            renderer: MeshRenderer::new(&rs.device),
            texture: None,
            last: None,
        });
        let ppp = ui.ctx().pixels_per_point();
        let px = [
            ((rect.width() * ppp).round() as u32).clamp(1, murmel_render::MAX_SIDE),
            ((rect.height() * ppp).round() as u32).clamp(1, murmel_render::MAX_SIDE),
        ];
        let Some(drawn) = self.session.drawn() else { return };
        let display = &self.session.display;
        let key = format!("{cam:?}|{}|{:?}|{px:?}|{}", drawn.revision, drawn.planes, display.geometry_alpha());
        if g.last.as_deref() != Some(key.as_str()) {
            let start = std::time::Instant::now();
            g.renderer.render(
                &rs.device,
                &rs.queue,
                &View {
                    surface: Some(drawn.surface),
                    revision: drawn.revision,
                    camera: cam,
                    size: px,
                    bg_top: palette.viewport_top.linear(),
                    bg_bottom: palette.viewport_bottom.linear(),
                    bg_angle: 0.0,
                    faces: display.draw_faces(),
                    edges: display.draw_edges(),
                    line_width: 1.0,
                    transparent: false,
                    field: None,
                    scale: ppp,
                    clip_planes: drawn.planes.as_slice(),
                    clip_kinds: drawn.kinds.as_slice(),
                    cutouts: &[],
                    layer: drawn.layer,
                    slice: None,
                    iso: None,
                    geometry_alpha: display.geometry_alpha(),
                    sight: None,
                    tile: None,
                    blocks: None,
                },
            );
            if let Some(view) = g.renderer.egui_view() {
                let mut r = rs.renderer.write();
                match g.texture {
                    Some((id, _)) => {
                        r.update_egui_texture_from_wgpu_texture(&rs.device, view, eframe::wgpu::FilterMode::Linear, id);
                        g.texture = Some((id, px));
                    }
                    None => {
                        let id = r.register_native_texture(&rs.device, view, eframe::wgpu::FilterMode::Linear);
                        g.texture = Some((id, px));
                    }
                }
            }
            g.last = Some(key);
            self.frame_ms[1] = 1e3 * start.elapsed().as_secs_f64();
        }
        if let Some((id, _)) = g.texture {
            painter.image(id, rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    fn navigate(&mut self, action: Action, pivot: Option<V3>, d: egui::Vec2, rect: Rect, aspect: f64) {
        let nav = self.session.navigation.clone();
        let cam = &mut self.session.camera;
        let (dx, dy) = (f64::from(d.x), f64::from(d.y));
        match action {
            Action::Orbit => {
                let (dyaw, dpitch) = cam.drag_orbit(nav.orbit, dx, dy, nav.orbit_speed);
                match pivot {
                    Some(p) => cam.orbit_about(nav.orbit, dyaw, dpitch, p),
                    None => cam.orbit_with(nav.orbit, dyaw, dpitch),
                }
            }
            Action::Pan => cam.pan(dx, dy, f64::from(rect.height())),
            Action::Zoom => cam.zoom((dy * nav.zoom_speed).exp(), None, aspect),
            Action::Roll => cam.roll(-dx * nav.orbit_speed),
            _ => {}
        }
    }

    fn view(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if rect.width() < 10.0 || rect.height() < 10.0 {
            return;
        }
        self.rect = Some(rect);
        let aspect = f64::from(rect.width() / rect.height());
        if !self.fitted {
            self.fit(aspect);
            self.fitted = true;
        }
        let hover = resp.hover_pos();
        self.hovered = hover.is_some();
        let (time, mods, scroll, pinch, busy, rock_key, press, pointer, plane_key) = ui.input(|i| {
            (
                i.time,
                i.modifiers,
                i.smooth_scroll_delta.y,
                i.zoom_delta(),
                i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down() || !i.events.is_empty(),
                i.key_down(Key::R),
                i.pointer.press_origin(),
                i.pointer.latest_pos(),
                i.key_pressed(Key::P),
            )
        });
        let (alt, shift) = (mods.alt, mods.shift);
        let typing = ui.ctx().text_edit_focused();
        if busy {
            self.active_at = time;
        }
        // Zoom about the pointer, by MurmelCraft's binding.
        if let Some(h) = hover {
            let nav = &self.session.navigation;
            let wheel = if nav.invert_zoom { f64::from(scroll) } else { -f64::from(scroll) };
            let factor = (wheel * nav.zoom_speed).exp() / f64::from(pinch).max(1e-6);
            if (factor - 1.0).abs() > 1e-6 {
                let c = rect.center();
                let ndc = [
                    f64::from((h.x - c.x) / (0.5 * rect.width())),
                    f64::from((c.y - h.y) / (0.5 * rect.height())),
                ];
                let at = nav.zoom_to_cursor.then_some(ndc);
                self.session.camera.zoom(factor, at, aspect);
            }
        }
        // The rock view: while R is held, or while the pointer rests.
        let rocking = self.drag.is_none() && !typing && (rock_key || (self.cues.rock_idle && time - self.active_at > 2.5));
        let angle = match (self.rock_fixed, rocking) {
            (Some(a), _) => a,
            (None, true) => {
                let from = *self.rock_from.get_or_insert(time);
                ui.ctx().request_repaint();
                3.5 * (std::f64::consts::TAU * (time - from) / 3.2).sin()
            }
            (None, false) => {
                self.rock_from = None;
                0.0
            }
        };
        let mut cam = self.session.camera.clone();
        if angle != 0.0 {
            cam.orbit_free(angle, 0.0);
        }
        let Some((origin, radius)) = self.session.drawn().map(|d| (d.surface.origin, d.surface.radius)) else {
            return;
        };
        let eye = Eye {
            at: cam.eye().to_array(),
            fwd: mul3(cam.to_eye().to_array(), -1.0),
            ortho: cam.is_orthographic(),
            project: Box::new(cam.projector(origin, radius, aspect)),
            cam: cam.clone(),
            rect,
            aspect,
        };
        self.last_view = Some((cam.clone(), origin, radius));
        self.draw_geometry(ui, frame, rect, &cam);

        let base = self.history.doc().clone();
        let scene = self.scene_of(&base);
        if plane_key && !typing {
            let at = hover.and_then(|h| self.wall_under(&eye, h)).map(|w| w.0);
            self.set_plane(!self.plane.on, at);
        }

        // Presses and drags.
        let started = [
            (PointerButton::Primary, Button::Primary),
            (PointerButton::Secondary, Button::Secondary),
            (PointerButton::Middle, Button::Middle),
        ]
        .into_iter()
        .find(|b| resp.drag_started_by(b.0));
        if let Some((button, nav_button)) = started {
            let at = press.or(hover).unwrap_or(rect.center());
            let mut drag = None;
            if button == PointerButton::Primary && !mods.mac_cmd && !mods.ctrl {
                match self.tool {
                    Tool3::Move => {
                        if let Some(v) = self.corner_under(&eye, &base, at, None) {
                            self.selection = Selection3::Corner(v);
                            drag = Some(Drag3::Corner { v });
                        }
                    }
                    Tool3::Extrude => {
                        if let Some((ring, _)) = self.face_under(&eye, &base, &scene, at, true) {
                            let rings = if shift { front_of(&base, &self.cx(), ring) } else { vec![ring] };
                            drag = self
                                .start_grow(&eye, &base, Lower::Faces(rings), alt, at)
                                .map(|g| Drag3::Grow(Box::new(g)));
                        }
                    }
                    Tool3::Corners | Tool3::Section => {
                        if self.picks.len() == 4 && self.on_pending(&eye, &base, at) {
                            let picks = [self.picks[0], self.picks[1], self.picks[2], self.picks[3]];
                            drag = self
                                .start_grow(&eye, &base, Lower::Pending(picks), alt, at)
                                .map(|g| Drag3::Grow(Box::new(g)));
                        }
                    }
                    Tool3::Split | Tool3::Connect | Tool3::Blocks => {}
                }
            }
            let nav_mods = Mods {
                cmd: mods.mac_cmd,
                shift: mods.shift,
                ctrl: mods.ctrl,
                alt: mods.alt,
            };
            self.drag = drag.or_else(|| {
                self.session
                    .navigation
                    .drag(nav_button, nav_mods)
                    .map(|a| Drag3::Navigate(a, self.wall_under(&eye, at).map(|w| w.0)))
            });
        }
        if resp.dragged() {
            let at = pointer.or(hover).unwrap_or(rect.center());
            match self.drag.take() {
                Some(Drag3::Navigate(action, pivot)) => {
                    self.navigate(action, pivot, resp.drag_delta(), rect, aspect);
                    self.drag = Some(Drag3::Navigate(action, pivot));
                }
                Some(Drag3::Corner { v }) => {
                    if let Some(t) = self.corner_target(&eye, &base, v, at, alt) {
                        self.weld_onto = t.old;
                        let tie = if t.old.is_some() { base.tie(v) } else { t.tie };
                        match move_corner3(&base, &self.cx(), v, t.pos, tie) {
                            Ok(d) => {
                                self.live = Some(d);
                                self.message = Some((
                                    match t.kind {
                                        "weld" => "Release to weld the two corners.".to_string(),
                                        k => format!("Corner on: {k}."),
                                    },
                                    false,
                                ));
                            }
                            Err(e) => self.message = Some((format!("Refused: {e}"), true)),
                        }
                    }
                    self.drag = Some(Drag3::Corner { v });
                }
                Some(Drag3::Grow(g)) => {
                    let (distance, r) = self.grown(&eye, &base, &g, at);
                    match r {
                        Ok(d) => {
                            self.live = Some(d);
                            self.message = Some((format!("{} by {distance:.3}. Release to keep the block.", g.kind), false));
                        }
                        Err(e) => {
                            self.live = None;
                            self.message = Some((e, false));
                        }
                    }
                    self.drag = Some(Drag3::Grow(g));
                }
                None => {}
            }
        }
        if resp.drag_stopped() {
            match self.drag.take() {
                Some(Drag3::Corner { v }) => {
                    let live = self.live.take();
                    match self.weld_onto.take() {
                        Some(onto) => {
                            let r = weld3(&base, &self.cx(), v, onto);
                            self.commit(r, "Corners welded.");
                            self.selection = Selection3::None;
                        }
                        None => {
                            if let Some(d) = live {
                                self.commit(Ok(d), "Corner moved.");
                            }
                        }
                    }
                }
                Some(Drag3::Grow(g)) => {
                    if let Some(d) = self.live.take() {
                        let n = d.file.blocks.len() - base.file.blocks.len();
                        self.commit(Ok(d), &format!("{}: {n} block{} added.", g.kind, if n == 1 { "" } else { "s" }));
                        self.picks.clear();
                    }
                }
                _ => {}
            }
            self.live = None;
        }

        // Clicks.
        let snap = match (hover, self.tool, self.drag.is_some()) {
            (Some(h), Tool3::Corners, false) => self.snap_at(&eye, &base, h, None, mods.ctrl).map(|s| self.inset_of(s)),
            _ => None,
        };
        let section = match (hover, self.tool, self.drag.is_some()) {
            (Some(h), Tool3::Section, false) if self.picks.len() != 4 => self.section_under(&eye, h),
            _ => None,
        };
        let over_corner = hover.and_then(|h| self.corner_under(&eye, &base, h, None));
        let over_edge = hover.and_then(|h| self.edge_under(&eye, &scene, h));
        let open_only = matches!(self.tool, Tool3::Extrude | Tool3::Connect);
        let over_face = hover.and_then(|h| self.face_under(&eye, &base, &scene, h, open_only));
        // Connect: what the second click would make, shown while pointing.
        let joined = match (self.tool, self.connect_from, over_face, self.drag.is_some()) {
            (Tool3::Connect, Some(from), Some((to, _)), false) if from != to => Some(self.join(&base, from, to, shift)),
            // Blocks: what Enter would make of the picked blocks.
            (Tool3::Blocks, _, _, false) => self.blocks_result(&base),
            _ => None,
        };
        if self.tool == Tool3::Blocks
            && let Some((r, _)) = &joined
        {
            self.message = Some(match r {
                Ok(d) => (
                    match d.file.blocks.len() - base.file.blocks.len() {
                        1 => "Shown: 1 block more. Enter applies it, Esc drops it.".to_string(),
                        n => format!("Shown: {n} blocks more. Enter applies it, Esc drops it."),
                    },
                    false,
                ),
                Err(e) => (format!("Not possible: {e}"), true),
            });
        }
        if resp.clicked()
            && let Some(h) = hover
        {
            match self.tool {
                Tool3::Corners => match snap {
                    Some(s) => {
                        if self.picks.len() == 4 {
                            // A fifth corner: the face is the first of two.
                        }
                        self.picks.push(s.pick());
                        match self.picks.len() {
                            4 => {
                                let pts = [0, 1, 2, 3].map(|k| Self::pick_pos(&base, self.picks[k]));
                                let order = ring_order(&pts);
                                self.picks = order.iter().map(|&k| self.picks[k]).collect();
                                self.message = Some((
                                    "A face. Drag it to pull a block from it, or click the four corners across.".into(),
                                    false,
                                ));
                            }
                            8 => {
                                let picks: [Pick3; 8] = std::array::from_fn(|k| self.picks[k]);
                                let r = add_hex_by_corners(&base, &self.cx(), &picks);
                                self.commit(r, "Block added, corner by corner.");
                                self.picks.clear();
                            }
                            n => self.message = Some((format!("Corner {n} on: {}.", s.kind), false)),
                        }
                    }
                    None => {
                        self.message = Some((
                            "Nothing to put a corner on here. P switches the work plane on for corners inside.".into(),
                            true,
                        ));
                    }
                },
                Tool3::Section => match section {
                    Some(ring) if self.picks.len() != 4 => {
                        self.picks = ring
                            .iter()
                            .map(|&(p, t)| self.corner_at(&base, p, None).map_or(Pick3::New(p, t), Pick3::Old))
                            .collect();
                        self.message = Some(("A face across the duct. Drag it along the duct to sweep a block.".into(), false));
                    }
                    Some(_) => self.picks.clear(),
                    None => self.message = Some(("No closed section here.".into(), true)),
                },
                Tool3::Connect => match (self.connect_from, over_face) {
                    (None, Some((ring, _))) => {
                        self.connect_from = Some(ring);
                        self.message = Some((
                            "Now click the face to connect it to. Shift + click welds this face onto that one.".into(),
                            false,
                        ));
                    }
                    (Some(from), Some((to, _))) if from != to => {
                        let (r, said) = self.join(&base, from, to, shift);
                        if self.commit(r, said) {
                            self.connect_from = None;
                        }
                    }
                    (Some(_), _) => {
                        self.connect_from = None;
                        self.message = None;
                    }
                    (None, None) => self.message = Some(("Click an outside face of a block that is not on the wall.".into(), true)),
                },
                Tool3::Blocks => match over_face {
                    Some((_, block)) => self.pick_block(block, shift),
                    None => self.message = Some(("Click a block to pick it.".into(), true)),
                },
                Tool3::Split => match over_edge {
                    Some((a, b, t)) => {
                        let r = split3(&base, &self.cx(), a, b, t);
                        self.commit(r, "Split.");
                    }
                    None => self.message = Some(("Click an edge to split its chain of blocks there.".into(), true)),
                },
                Tool3::Move | Tool3::Extrude => {
                    if let (true, Tool3::Move, Some((a, b, _)), Some((p, _))) = (shift, self.tool, over_edge, self.wall_under(&eye, h)) {
                        let r = add_via(&base, &self.cx(), a, b, p);
                        self.commit(r, "Must-pass point added. Backspace takes the last one away.");
                        self.selection = Selection3::Edge(a, b);
                    } else {
                        self.selection = match (over_corner, over_edge, over_face) {
                            (Some(v), _, _) => Selection3::Corner(v),
                            (_, Some((a, b, _)), _) => Selection3::Edge(a, b),
                            (_, _, Some((_, block))) => Selection3::Block(block),
                            _ => Selection3::None,
                        };
                    }
                }
            }
        }
        // Tab: the next way of the edge under the pointer.
        if std::mem::take(&mut self.tab) {
            let kept = self
                .tab_edge
                .filter(|t| hover.is_some_and(|h| h.distance(t.2) < 2.0))
                .map(|t| (t.0, t.1));
            let edge = kept.or(over_edge.map(|e| (e.0, e.1))).or(match self.selection {
                Selection3::Edge(a, b) => Some((a, b)),
                _ => None,
            });
            match edge {
                Some((a, b)) => {
                    self.cycle(a, b);
                    self.selection = Selection3::Edge(a, b);
                    self.tab_edge = hover.map(|h| (a, b, h));
                }
                None => {
                    self.message = Some((
                        "Point at an edge, then Tab steps its way: straight, on the wall, along the line.".into(),
                        true,
                    ))
                }
            }
        }

        // The block layer.
        let preview = self.live.clone().or_else(|| joined.and_then(|j| j.0.ok()));
        let previewed = preview.is_some();
        let doc = preview.unwrap_or(base);
        let scene = if previewed { Rc::new(scene3(&doc, &self.cx())) } else { scene };
        let painter = ui.painter_at(rect);
        self.paint(
            &painter,
            &eye,
            &doc,
            &scene,
            (over_corner, over_edge.map(|e| (e.0, e.1)), over_face.map(|f| f.0)),
        );

        let t = &self.tokens;
        let accent = t.c("accent");
        // The work plane's cut.
        if self.plane.on {
            for l in &self.plane_loops {
                let mut pts: Vec<Pos2> = l.pts.iter().filter_map(|&p| eye.screen(p)).collect();
                if l.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.add(Shape::line(pts, Stroke::new(1.6, t.c("plane"))));
            }
            for m in &self.plane_marks {
                if let Some(s) = eye.screen(m.2) {
                    self.corner_mark(&painter, s, Tie3::Line { line: 0, s: 0.0 }, t.c("plane"), 3.0);
                }
            }
        }
        // The corners clicked so far, and the face they make.
        let picked: Vec<Pos2> = self.picks.iter().filter_map(|&k| eye.screen(Self::pick_pos(&doc, k))).collect();
        if self.live.is_none() {
            if picked.len() == 4 && self.picks.len() == 4 {
                painter.add(Shape::convex_polygon(picked.clone(), glass(accent, 0.22), Stroke::new(2.0, accent)));
            } else if self.picks.len() < 4 {
                painter.add(Shape::line(picked.clone(), Stroke::new(1.5, accent)));
            } else {
                painter.add(Shape::convex_polygon(
                    picked[..4].to_vec(),
                    glass(accent, 0.12),
                    Stroke::new(1.5, accent),
                ));
                painter.add(Shape::line(picked[4..].to_vec(), Stroke::new(1.5, accent)));
            }
            for (k, s) in picked.iter().enumerate() {
                let tie = match self.picks[k] {
                    Pick3::Old(v) => doc.tie(v),
                    Pick3::New(_, t) => t,
                };
                self.corner_mark(&painter, *s, tie, accent, 5.0);
            }
        }
        // The section the pointer shows.
        if let Some(ring) = section {
            let pts: Vec<Pos2> = ring.iter().filter_map(|r| eye.screen(r.0)).collect();
            if pts.len() == 4 {
                painter.add(Shape::convex_polygon(pts.clone(), glass(accent, 0.14), Stroke::new(1.5, accent)));
                for (k, s) in pts.iter().enumerate() {
                    self.corner_mark(&painter, *s, ring[k].1, accent, 4.5);
                }
            }
        }
        // The snap marker with the target's name.
        if let Some(s) = snap
            && let Some(at) = eye.screen(s.pos)
        {
            painter.circle_stroke(at, 8.0, Stroke::new(1.6, accent));
            self.corner_mark(&painter, at, s.tie, accent, 3.5);
            painter.text(
                at + vec2(12.0, -12.0),
                Align2::LEFT_BOTTOM,
                s.kind,
                FontId::proportional(12.0),
                t.c("text"),
            );
        }
        // Where a split would be.
        if self.tool == Tool3::Split
            && let Some((a, b, share)) = over_edge
            && let Some(e) = scene.edges.iter().find(|e| key(e.a, e.b) == key(a, b))
        {
            let n = doc.count_of(a, b).unwrap_or(1).max(1);
            let cell = ((share * n as f64).round() as usize).clamp(1, n.saturating_sub(1).max(1));
            if let Some(s) = eye.screen(at_fraction3(&e.pts, cell as f64 / n as f64)) {
                painter.circle_filled(s, 5.0, accent);
                let text = if n < 2 {
                    "one cell: raise the count first".to_string()
                } else {
                    format!("split after cell {cell} of {n}")
                };
                painter.text(
                    s + vec2(10.0, -10.0),
                    Align2::LEFT_BOTTOM,
                    text,
                    FontId::proportional(12.0),
                    t.c("text"),
                );
            }
        }
        if let Some(onto) = self.weld_onto
            && let Some(s) = eye.screen(doc.p(onto))
        {
            painter.circle_stroke(s, 10.0, Stroke::new(2.0, accent));
        }
        if rocking && self.rock_fixed.is_none() {
            painter.text(
                rect.left_top() + vec2(12.0, 10.0),
                Align2::LEFT_TOP,
                "rock view (move the pointer to stop)",
                FontId::proportional(12.0),
                t.c("text_dim"),
            );
        }
    }

    /// The block layer with its depth cues (decision card 14): what lies
    /// behind a wall dimmed and dashed, far edges fainter and thinner, a
    /// halo that keeps a near edge clear of the ones behind it.
    fn paint(&self, painter: &egui::Painter, eye: &Eye, doc: &Doc3, scene: &Scene3, over: Over) {
        let t = &self.tokens;
        let bg = t.c("bg");
        let cx = self.cx();
        let (mid, half) = (eye.depth(self.surf.centre), 0.5 * self.surf.diag);
        let far = |p: V3| (((eye.depth(p) - (mid - half)) / (2.0 * half)).clamp(0.0, 1.0)) as f32;
        let hidden = |p: V3| self.cues.hidden && self.hidden(eye, p);
        let selected_block = match self.selection {
            Selection3::Block(b) if b < doc.file.blocks.len() => Some(b),
            _ => None,
        };
        // Focus: the selected block and the blocks that share a face with
        // it are drawn in full, every other block is a ghost.
        let in_focus: Option<Vec<bool>> = selected_block.filter(|_| self.cues.focus).map(|b| {
            let mine = doc.file.blocks[b].vertices;
            doc.file
                .blocks
                .iter()
                .map(|o| o.vertices.iter().filter(|v| mine.contains(v)).count() >= 4)
                .collect()
        });
        let ghost = |block: usize| in_focus.as_ref().is_some_and(|f| !f[block]);

        // Faces: the tint of the faces on the wall, far ones first.
        let mut faces: Vec<(f64, egui::Mesh)> = Vec::new();
        for f in &scene.faces {
            let first = self.connect_from == Some(f.ring) || self.tool == Tool3::Blocks && self.picked.contains(&f.block);
            let hot = first
                || over.2.is_some_and(|r| r == f.ring)
                    && matches!(self.tool, Tool3::Extrude | Tool3::Move | Tool3::Connect | Tool3::Blocks);
            let chosen = selected_block == Some(f.block) && !self.cues.focus;
            let show = if f.wall { self.cues.tint } else { self.cues.flat_faces };
            if !(show || hot || chosen) || (ghost(f.block) && !hot) {
                continue;
            }
            let centre = mean3(&f.ring.map(|v| doc.p(v)));
            let colour = if hot || chosen { t.c("accent") } else { t.nth("block", f.block) };
            let behind = hidden(centre);
            let alpha = match (hot || chosen, f.wall, behind) {
                (true, _, _) if first => 0.45,
                (true, _, _) => 0.30,
                (_, true, false) => 0.20,
                (_, true, true) => 0.09,
                (_, false, _) => 0.10,
            };
            let n = if f.wall { 4 } else { 1 };
            let grid = if f.wall {
                face_patch(doc, &cx, f.ring, n)
            } else {
                vec![vec![doc.p(f.ring[0]), doc.p(f.ring[3])], vec![doc.p(f.ring[1]), doc.p(f.ring[2])]]
            };
            let mut mesh = egui::Mesh::default();
            let mut ok = true;
            for row in &grid {
                for &p in row {
                    match eye.screen(p) {
                        Some(s) => mesh.colored_vertex(s, glass(colour, alpha)),
                        None => ok = false,
                    }
                }
            }
            if !ok {
                continue;
            }
            let m = (n + 1) as u32;
            for i in 0..n as u32 {
                for j in 0..n as u32 {
                    let a = i * m + j;
                    mesh.add_triangle(a, a + m, a + m + 1);
                    mesh.add_triangle(a, a + m + 1, a + 1);
                }
            }
            faces.push((eye.depth(centre), mesh));
        }
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, mesh) in faces {
            painter.add(Shape::mesh(mesh));
        }

        // Edges: runs behind a wall first, then the others from far to near.
        let chains = doc.chains();
        let step = 0.03 * self.surf.diag;
        let mut front: Vec<Run> = Vec::new();
        // What is drawn of the edges: each edge once, or with shrink on
        // each block's own twelve, drawn in towards the block's middle.
        // A ghost is thin and faint and has no halo. A shrunk edge is
        // hidden where the edge itself is: drawn in, it would lie behind
        // the wall everywhere.
        let shrink = f64::from(self.cues.shrink.clamp(0.0, 0.5));
        let mut lines: Vec<(usize, Option<V3>, bool, Option<usize>)> = Vec::new();
        if shrink > 0.0 {
            let index: HashMap<(usize, usize), usize> = scene.edges.iter().enumerate().map(|(i, e)| (key(e.a, e.b), i)).collect();
            for (b, block) in doc.file.blocks.iter().enumerate() {
                let middle = mean3(&block.vertices.map(|v| doc.p(v)));
                for &(i, j) in HEX_EDGES.iter().flatten() {
                    if let Some(&e) = index.get(&key(block.vertices[i], block.vertices[j])) {
                        lines.push((e, Some(middle), ghost(b), Some(b)));
                    }
                }
            }
        } else {
            for (i, e) in scene.edges.iter().enumerate() {
                let all_ghosts = in_focus.is_some() && doc.edge_blocks(e.a, e.b).iter().all(|&(b, _)| ghost(b));
                lines.push((i, None, all_ghosts, None));
            }
        }
        for (i, middle, is_ghost, owner) in &lines {
            let e = &scene.edges[*i];
            let hot =
                over.1 == Some((e.a, e.b)) || self.selection == Selection3::Edge(e.a, e.b) || self.selection == Selection3::Edge(e.b, e.a);
            let colour = match (hot, self.colour, owner) {
                (true, _, _) => t.c("select"),
                (_, Colour3::PerBlock, Some(b)) => t.nth("block", *b),
                _ => self.edge_colour(doc, e, &chains),
            };
            let pts = fine(&e.pts, step);
            let place = |p: V3| middle.map_or(p, |m| lerp3(p, m, shrink));
            if *is_ghost && !hot {
                let on_screen: Vec<Pos2> = pts.iter().filter_map(|&p| eye.screen(place(p))).collect();
                if on_screen.len() == pts.len() {
                    painter.add(Shape::line(on_screen, Stroke::new(1.0, mix(colour, bg, 0.72))));
                }
                continue;
            }
            let base_width = if hot { 3.2 } else { 2.2 };
            let mut run: Vec<Pos2> = Vec::new();
            let mut looks: Vec<(Color32, f32)> = Vec::new();
            let mut depth = 0.0;
            let mut run_hidden = false;
            let flush = |run: &mut Vec<Pos2>, looks: &mut Vec<(Color32, f32)>, was_hidden: bool, depth: f64, front: &mut Vec<Run>| {
                if run.len() > 1 {
                    if was_hidden {
                        let (c, w) = looks[looks.len() / 2];
                        painter.extend(Shape::dashed_line(run, Stroke::new(0.65 * w, mix(c, bg, 0.5)), 5.0, 4.0));
                    } else {
                        front.push((depth / (run.len() - 1) as f64, std::mem::take(run), std::mem::take(looks)));
                    }
                }
                run.clear();
                looks.clear();
            };
            for w in pts.windows(2) {
                let (Some(a), Some(b)) = (eye.screen(place(w[0])), eye.screen(place(w[1]))) else {
                    flush(&mut run, &mut looks, run_hidden, depth, &mut front);
                    depth = 0.0;
                    continue;
                };
                let h = hidden(lerp3(w[0], w[1], 0.5));
                let m = place(lerp3(w[0], w[1], 0.5));
                if h != run_hidden || run.is_empty() {
                    flush(&mut run, &mut looks, run_hidden, depth, &mut front);
                    depth = 0.0;
                    run_hidden = h;
                    run.push(a);
                }
                run.push(b);
                let f = if self.cues.fade { far(m) } else { 0.0 };
                looks.push((mix(colour, bg, 0.6 * f), base_width * (1.15 - 0.45 * f)));
                depth += eye.depth(m);
            }
            flush(&mut run, &mut looks, run_hidden, depth, &mut front);
        }
        front.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, run, looks) in front {
            if self.cues.halo {
                let widest = looks.iter().map(|l| l.1).fold(0.0, f32::max);
                painter.add(Shape::line(run.clone(), Stroke::new(widest + 3.0, t.c("halo"))));
            }
            for (k, (c, w)) in looks.iter().enumerate() {
                painter.line_segment([run[k], run[k + 1]], Stroke::new(*w, *c));
            }
        }
        // Cell counts by chain, and must-pass points.
        if self.colour == Colour3::ByChain {
            for e in &scene.edges {
                if let (Some(s), Some(n)) = (eye.screen(at_fraction3(&e.pts, 0.5)), doc.count_of(e.a, e.b)) {
                    painter.text(s, Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), t.c("text"));
                }
            }
        }
        for via in doc.vias.values().flatten() {
            if let Some(s) = eye.screen(*via) {
                painter.circle_stroke(s, 4.0, Stroke::new(1.6, t.c("select")));
            }
        }
        // Corners.
        for v in doc.corners() {
            let p = doc.p(v);
            let Some(s) = eye.screen(p) else { continue };
            let hot = over.0 == Some(v) || self.selection == Selection3::Corner(v);
            let f = if self.cues.fade { far(p) } else { 0.0 };
            let mut colour = if hot { t.c("select") } else { mix(t.c("edge_one"), bg, 0.5 * f) };
            if hidden(p) && !hot {
                colour = mix(colour, bg, 0.45);
            }
            self.corner_mark(painter, s, doc.tie(v), colour, if hot { 6.0 } else { 4.5 - 1.2 * f });
        }
    }

    fn panel(&mut self, ui: &mut Ui) {
        let t_dim = self.tokens.c("text_dim");
        ui.add_space(6.0);
        ui.heading("Blocking prototype");
        ui.colored_label(t_dim, "Rounds 2 to 4: 3D. Throwaway, not the product.");
        ui.colored_label(
            t_dim,
            format!(
                "{}: {} triangles, {} sharp lines",
                self.surface,
                self.surf.tris.len(),
                self.surf.lines.len()
            ),
        );
        ui.colored_label(
            t_dim,
            format!(
                "last frame: {:.0} ms, of that {:.0} ms the geometry",
                self.frame_ms[0], self.frame_ms[1]
            ),
        );
        ui.separator();
        ui.strong("Tool");
        for (tool, name, k) in Tool3::ALL {
            if ui.selectable_label(self.tool == tool, format!("{name}   ({k})")).clicked() {
                self.set_tool(tool);
            }
        }
        if self.tool == Tool3::Blocks {
            self.blocks_panel(ui);
        }
        ui.separator();
        ui.strong("A new corner snaps to");
        ui.checkbox(&mut self.snap.line_corners, "corners of sharp lines");
        ui.checkbox(&mut self.snap.block_corners, "corners of blocks");
        ui.checkbox(&mut self.snap.triangle_corners, "corners of triangles");
        ui.checkbox(&mut self.snap.lines, "sharp lines");
        ui.colored_label(t_dim, "Else it lies on the wall. Ctrl: the wall only.");
        ui.add(egui::Slider::new(&mut self.snap.radius, 4.0..=30.0).text("reach, pixels"));
        ui.horizontal(|ui| {
            let label = ui.label("inside the wall by");
            ui.add(
                egui::DragValue::new(&mut self.inset)
                    .speed(0.001 * self.surf.diag)
                    .range(0.0..=0.5 * self.surf.diag)
                    .max_decimals(4),
            )
            .labelled_by(label.id);
            ui.colored_label(t_dim, "(0: on it)");
        });
        if let Selection3::Corner(v) = self.selection
            && self.history.doc().corners().contains(&v)
        {
            let mut p = self.history.doc().p(v);
            let mut typed = false;
            ui.horizontal(|ui| {
                let label = ui.label("Selected corner at");
                for x in &mut p {
                    let field = ui.add(egui::DragValue::new(x).speed(0.001 * self.surf.diag).max_decimals(4));
                    typed |= field.labelled_by(label.id).changed();
                }
            });
            if typed {
                // A typed place: tied to what lies exactly there, else free.
                let (q, tie) = tie_at(&self.surf, p, 1e-6 * self.surf.diag);
                let r = move_corner3(self.history.doc(), &self.cx(), v, q, tie);
                self.commit(r, "Corner moved to the typed place.");
            }
        }
        ui.separator();
        ui.strong("Work plane (P)");
        let mut on = self.plane.on;
        if ui.checkbox(&mut on, "cut the geometry, corners inside land on it").changed() {
            self.set_plane(on, None);
        }
        if self.plane.on {
            ui.horizontal(|ui| {
                for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                    if ui.selectable_label(self.plane.normal[axis].abs() > 0.5, name).clicked() {
                        self.set_plane_axis(axis);
                    }
                }
                if ui.button("Flip").clicked() {
                    self.plane.normal = mul3(self.plane.normal, -1.0);
                    self.apply_plane();
                }
            });
            let axis = (0..3).find(|&a| self.plane.normal[a].abs() > 0.5).unwrap_or(2);
            let mut at = self.plane.origin[axis];
            ui.horizontal(|ui| {
                let label = ui.label("at");
                if ui
                    .add(egui::DragValue::new(&mut at).speed(0.002 * self.surf.diag).max_decimals(4))
                    .labelled_by(label.id)
                    .changed()
                {
                    self.plane.origin[axis] = at;
                    self.apply_plane();
                }
                ui.colored_label(t_dim, "(arrow up and down step it)");
            });
        }
        ui.separator();
        ui.strong("Edges");
        ui.checkbox(&mut self.smart, "default rule: line, else wall, else straight");
        ui.add(egui::Slider::new(&mut self.cells, 1..=40).text("cells on a new edge"));
        if let Selection3::Edge(a, b) = self.selection {
            let doc = self.history.doc();
            if doc.edges().contains(&key(a, b)) {
                let way = match (doc.route(a, b), resolve3(doc, &self.cx(), a, b)) {
                    (Route3::Auto, Way3::Line { .. }) => "default rule: along the line",
                    (Route3::Auto, Way3::Wall) => "default rule: on the wall",
                    (Route3::Auto, Way3::Straight) => "default rule: straight",
                    (_, Way3::Line { .. }) => "set: along the line",
                    (_, Way3::Wall) => "set: on the wall",
                    (_, Way3::Straight) => "set: straight",
                    (_, Way3::Through) => "through its points, in space",
                };
                let n = doc.count_of(a, b).unwrap_or(0);
                let vias = doc.via(a, b).len();
                ui.label(format!("Selected edge: {way}"));
                ui.label(format!("{vias} must-pass point{}", if vias == 1 { "" } else { "s" }));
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
            }
        } else {
            ui.colored_label(t_dim, "Tab on an edge: straight, on the wall, along the line, default.");
        }
        ui.separator();
        ui.strong("Display");
        egui::ComboBox::from_label("edge colours (C)")
            .selected_text(self.colour.name())
            .show_ui(ui, |ui| {
                for m in Colour3::ALL {
                    ui.selectable_value(&mut self.colour, m, m.name());
                }
            });
        self.legend(ui);
        let before = self.cues.opacity;
        ui.add(egui::Slider::new(&mut self.cues.opacity, 0.05..=1.0).text("geometry opacity"));
        if before != self.cues.opacity {
            self.session.display.geometry.opacity = self.cues.opacity;
            self.session.redraw();
        }
        ui.checkbox(&mut self.cues.hidden, "behind a wall: dimmed and dashed");
        ui.checkbox(&mut self.cues.fade, "far edges fainter and thinner");
        ui.checkbox(&mut self.cues.halo, "halo: a near edge keeps clear of far ones");
        ui.checkbox(&mut self.cues.rock_idle, "rock the view while the pointer rests (hold R: now)");
        ui.checkbox(&mut self.cues.tint, "tint block faces on the wall");
        let mut covered = self.cover_on;
        if ui
            .checkbox(&mut covered, "colour the wall's triangles by the block on them")
            .changed()
        {
            self.set_cover(covered);
        }
        if let Some(c) = &self.cover {
            let bare = c.block.iter().filter(|b| b.is_none()).count();
            let (colour, text) = if bare == 0 {
                (self.tokens.c("ok"), "The whole wall is under a block.".to_string())
            } else {
                (
                    self.tokens.c("problem"),
                    format!("{:.1} % of the wall is under a block; {bare} triangles are not.", 100.0 * c.share()),
                )
            };
            ui.colored_label(colour, text);
        }
        ui.checkbox(&mut self.cues.flat_faces, "show the other outside faces as panes");
        let mut shrunk = self.cues.shrink > 0.0;
        if ui.checkbox(&mut shrunk, "shrink every block towards its middle (H)").changed() {
            self.cues.shrink = if shrunk { 0.12 } else { 0.0 };
        }
        if shrunk {
            ui.add(egui::Slider::new(&mut self.cues.shrink, 0.02..=0.4).text("shrink"));
        }
        ui.checkbox(
            &mut self.cues.focus,
            "focus: all but the selected block and its neighbours are ghosts (G)",
        );
        ui.separator();
        ui.strong("Check (KoflCraft's own, after every edit)");
        let mut lenient = self.lenient;
        if ui.checkbox(&mut lenient, "keep a step the check refuses").changed() {
            self.set_lenient(lenient);
        }
        let doc = self.history.doc();
        if doc.file.blocks.is_empty() {
            ui.colored_label(t_dim, "No block yet.");
        } else if let Some(why) = &self.refused {
            ui.colored_label(
                self.tokens.c("problem"),
                format!("Refused: {}", why.split(';').next().unwrap_or(why)),
            );
        } else {
            let cells: usize = doc.file.blocks.iter().map(|b| b.cells.iter().product::<usize>()).sum();
            let free = doc.corners().into_iter().filter(|v| !doc.tie(*v).on_surface()).count();
            let wall = doc.file.patches.iter().find(|p| p.name == "wall").map_or(0, |p| p.faces.len());
            ui.colored_label(
                self.tokens.c("ok"),
                format!(
                    "Passed: {} blocks, {} cells, {} corners",
                    doc.file.blocks.len(),
                    cells,
                    doc.corners().len()
                ),
            );
            ui.colored_label(t_dim, format!("{wall} faces on the wall, {free} corners free."));
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(self.history.can_undo(), egui::Button::new("Undo")).clicked() {
                self.undo();
            }
            if ui.add_enabled(self.history.can_redo(), egui::Button::new("Redo")).clicked() {
                self.redo();
            }
            let label = if *self.history.doc() != self.saved { "Save *" } else { "Save" };
            if ui.button(label).clicked() {
                self.save();
            }
            if ui.button("Fit (F)").clicked() {
                self.fitted = false;
            }
        });
        ui.colored_label(t_dim, format!("Saves to {}", self.out.display()));
        ui.colored_label(
            t_dim,
            format!("Mouse: MurmelCraft's \"{}\" bindings.", self.session.navigation.preset),
        );
    }

    /// What is done with the picked blocks.
    fn blocks_panel(&mut self, ui: &mut Ui) {
        let t_dim = self.tokens.c("text_dim");
        ui.separator();
        ui.strong("Picked blocks");
        let all = self.history.doc().file.blocks.len();
        ui.horizontal(|ui| {
            ui.label(format!("{} of {all}", self.picked.len()));
            if ui.button("All").clicked() {
                self.picked = (0..all).collect();
            }
            if ui.button("None").clicked() {
                self.picked.clear();
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.blocks_do, BlocksDo::OGrid, "O-grid");
            ui.selectable_value(&mut self.blocks_do, BlocksDo::Mirror, "Mirror");
            ui.selectable_value(&mut self.blocks_do, BlocksDo::Copy, "Copy");
        });
        match self.blocks_do {
            BlocksDo::OGrid => {
                ui.colored_label(t_dim, "Depth of the ring, as a share of the picked blocks' shortest side:");
                ui.add(egui::Slider::new(&mut self.ring_share, 0.03..=0.45).text("ring depth"));
                ui.add(egui::Slider::new(&mut self.ring_cells, 1..=12).text("cells through it"));
                ui.colored_label(t_dim, "A ring block on every face on the wall; open ends stay open.");
            }
            BlocksDo::Mirror => {
                ui.colored_label(t_dim, "At the work plane (P). Corners in the plane are shared.");
            }
            BlocksDo::Copy => {
                ui.horizontal(|ui| {
                    let label = ui.label("moved by");
                    for x in &mut self.copy_by {
                        ui.add(egui::DragValue::new(x).speed(0.002 * self.surf.diag).max_decimals(4))
                            .labelled_by(label.id);
                    }
                });
                ui.colored_label(t_dim, "The copy's corners settle on the geometry where they land.");
            }
        }
        if ui
            .add_enabled(!self.picked.is_empty(), egui::Button::new("Apply (Enter)"))
            .clicked()
        {
            self.apply_blocks();
        }
    }

    fn legend(&self, ui: &mut Ui) {
        let t = &self.tokens;
        let rows: Vec<(Color32, &str)> = match self.colour {
            Colour3::ByTie => vec![
                (t.c("tie_follow"), "along a sharp line"),
                (t.c("tie_wall"), "on the wall"),
                (t.c("tie_straight"), "straight, both ends on the surface"),
                (t.c("tie_free"), "straight, an end is free"),
            ],
            Colour3::ByChain => vec![(t.c("text_dim"), "a colour per chain, the number is its cells")],
            Colour3::PerBlock => vec![(t.c("text_dim"), "a shared edge takes its first block's colour")],
            Colour3::One => Vec::new(),
        };
        for (c, text) in rows {
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 10.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.5, c));
                ui.colored_label(t.c("text_dim"), text);
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (tie, text) in [
                (Tie3::Fixed { v: 0 }, "line corner"),
                (Tie3::Line { line: 0, s: 0.0 }, "on a line"),
                (Tie3::Vertex { v: 0 }, "triangle corner"),
                (Tie3::Wall, "on the wall"),
                (Tie3::Free, "free"),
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

impl eframe::App for App3 {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.hovered {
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

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        let panel = egui::Frame::NONE.fill(self.tokens.c("panel")).inner_margin(10.0);
        egui::Panel::right("blocking3").exact_size(330.0).frame(panel).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.panel(ui));
        });
        egui::Panel::bottom("status3")
            .exact_size(28.0)
            .frame(panel)
            .show(ui, |ui| self.status(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.tokens.c("bg")))
            .show(ui, |ui| {
                let start = std::time::Instant::now();
                self.frame_ms[1] = 0.0;
                self.view(ui, frame);
                self.frame_ms[0] = 1e3 * start.elapsed().as_secs_f64();
            });
    }
}
