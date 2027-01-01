//! The viewer camera: a turntable about the up axis (Z up), so the horizon
//! never tilts, with the three projection modes of the UI spec.
//!
//! The camera looks at `target` from `distance` along the direction given
//! by `yaw` (about the up axis, from +X) and `pitch` (elevation). Matrices
//! are built relative to a scene origin so large coordinates keep their
//! precision in `f32`.

use crate::navigation::OrbitStyle;
use glam::{DMat4, DVec3, DVec4, Mat4};
use murmel_mesh::Bounds;
use serde::{Deserialize, Serialize};

/// Fusion's three modes (UI spec, Projection).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Projection {
    Orthographic,
    Perspective,
    /// Perspective while orbiting; orthographic after a standard view
    /// until the next orbit.
    #[default]
    PerspectiveOrthoFaces,
}

impl Projection {
    pub fn next(self) -> Projection {
        match self {
            Projection::Orthographic => Projection::Perspective,
            Projection::Perspective => Projection::PerspectiveOrthoFaces,
            Projection::PerspectiveOrthoFaces => Projection::Orthographic,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Projection::Orthographic => "orthographic",
            Projection::Perspective => "perspective",
            Projection::PerspectiveOrthoFaces => "perspective_ortho_faces",
        }
    }
}

/// The standard views: the 26 views of the view cube (6 faces, 12 edges,
/// 8 corners) and home (iso, fitted).
///
/// A cube view is the direction from the target to the eye, one of
/// -1, 0, 1 per axis: x right (+) or left (-), y back (+) or front (-),
/// z top (+) or bottom (-). Its name lists the parts front/back,
/// left/right, top/bottom, joined by `_`: `front`, `front_top`,
/// `front_right_top`; `iso` is `front_right_top`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandardView {
    Home,
    Cube([i8; 3]),
}

impl StandardView {
    pub const FRONT: StandardView = StandardView::Cube([0, -1, 0]);
    pub const BACK: StandardView = StandardView::Cube([0, 1, 0]);
    pub const LEFT: StandardView = StandardView::Cube([-1, 0, 0]);
    pub const RIGHT: StandardView = StandardView::Cube([1, 0, 0]);
    pub const TOP: StandardView = StandardView::Cube([0, 0, 1]);
    pub const BOTTOM: StandardView = StandardView::Cube([0, 0, -1]);
    pub const ISO: StandardView = StandardView::Cube([1, -1, 1]);

    /// The 26 cube views: faces, then edges, then corners.
    pub fn cube() -> Vec<StandardView> {
        let mut v = Vec::with_capacity(26);
        for parts in 1..=3 {
            for z in [0i8, 1, -1] {
                for y in [-1i8, 1, 0] {
                    for x in [1i8, -1, 0] {
                        let n = [x, y, z].iter().filter(|c| **c != 0).count();
                        if n == parts {
                            v.push(StandardView::Cube([x, y, z]));
                        }
                    }
                }
            }
        }
        v
    }

    /// Every name a tool accepts: the cube views, `iso` and `home`.
    pub fn names() -> Vec<String> {
        let mut v: Vec<String> = StandardView::cube().iter().map(|s| s.name()).collect();
        v.push("iso".into());
        v.push("home".into());
        v
    }

    pub fn name(self) -> String {
        let StandardView::Cube([x, y, z]) = self else {
            return "home".into();
        };
        let mut parts = Vec::new();
        match y {
            -1 => parts.push("front"),
            1 => parts.push("back"),
            _ => {}
        }
        match x {
            -1 => parts.push("left"),
            1 => parts.push("right"),
            _ => {}
        }
        match z {
            1 => parts.push("top"),
            -1 => parts.push("bottom"),
            _ => {}
        }
        parts.join("_")
    }

    /// The view a name gives, its parts in any order; `None` for an
    /// unknown part, a repeated axis or no part.
    pub fn parse(name: &str) -> Option<StandardView> {
        match name {
            "home" => return Some(StandardView::Home),
            "iso" => return Some(StandardView::ISO),
            _ => {}
        }
        let mut d = [0i8; 3];
        for part in name.split('_') {
            let (axis, sign) = match part {
                "right" => (0, 1),
                "left" => (0, -1),
                "back" => (1, 1),
                "front" => (1, -1),
                "top" => (2, 1),
                "bottom" => (2, -1),
                _ => return None,
            };
            if d[axis] != 0 {
                return None;
            }
            d[axis] = sign;
        }
        (d != [0; 3]).then_some(StandardView::Cube(d))
    }

    /// Unit vector from the target to the eye.
    pub fn direction(self) -> DVec3 {
        match self {
            StandardView::Home => StandardView::ISO.direction(),
            StandardView::Cube(d) => {
                DVec3::new(d[0] as f64, d[1] as f64, d[2] as f64).normalize_or(DVec3::Z)
            }
        }
    }

    /// Yaw and pitch in degrees. Front looks along +Y, right along -X,
    /// top down -Z with the front at the bottom of the screen.
    pub fn angles(self) -> (f64, f64) {
        let d = self.direction();
        let yaw = if d.x.abs() < 1e-12 && d.y.abs() < 1e-12 {
            -90.0
        } else {
            d.y.atan2(d.x).to_degrees()
        };
        (yaw, d.z.atan2(d.x.hypot(d.y)).to_degrees())
    }

    /// Face views snap to orthographic in `PerspectiveOrthoFaces`.
    pub fn is_face(self) -> bool {
        matches!(self, StandardView::Cube(d) if d.iter().filter(|c| **c != 0).count() == 1)
    }
}

impl Serialize for StandardView {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for StandardView {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        StandardView::parse(&s).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "unknown view {s}; a view joins front/back, left/right and top/bottom with _ (front_right_top), or is iso or home"
            ))
        })
    }
}

/// A screen axis of [`Camera::rotate`]: x to the right, y up, z out of the
/// screen towards the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenAxis {
    X,
    Y,
    Z,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub target: [f64; 3],
    pub distance: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub projection: Projection,
    /// Vertical field of view of the perspective projection.
    pub fov_deg: f64,
    /// In `PerspectiveOrthoFaces`: the view is snapped to a face.
    #[serde(default)]
    pub snapped: bool,
    /// Turn of the screen about the view direction, counter-clockwise on
    /// screen, in degrees (0 keeps the up axis up).
    #[serde(default)]
    pub roll_deg: f64,
}

impl Default for Camera {
    fn default() -> Self {
        let (yaw, pitch) = StandardView::ISO.angles();
        Self {
            target: [0.0; 3],
            distance: 5.0,
            yaw_deg: yaw,
            pitch_deg: pitch,
            projection: Projection::default(),
            fov_deg: 30.0,
            snapped: false,
            roll_deg: 0.0,
        }
    }
}

/// The matrices of one frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub view_proj: Mat4,
    /// Eye position relative to the origin.
    pub eye: [f32; 3],
    /// Unit vector from the target to the eye.
    pub to_eye: [f32; 3],
    /// Unit vector towards the key light: from the eye, a little above and
    /// to the left, so the faces of a box read in three tones.
    pub light: [f32; 3],
    /// Screen right and up as world unit vectors.
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub orthographic: bool,
}

impl Camera {
    /// Unit vector from the target to the eye.
    pub fn to_eye(&self) -> DVec3 {
        let (y, p) = (self.yaw_deg.to_radians(), self.pitch_deg.to_radians());
        DVec3::new(p.cos() * y.cos(), p.cos() * y.sin(), p.sin())
    }

    /// Screen right and up as world vectors, before the roll.
    fn level_basis(&self) -> (DVec3, DVec3) {
        let y = self.yaw_deg.to_radians();
        let right = DVec3::new(-y.sin(), y.cos(), 0.0);
        let up = self.to_eye().cross(right).normalize_or(DVec3::Z);
        (right, up)
    }

    /// Screen right and up as world vectors.
    pub fn basis(&self) -> (DVec3, DVec3) {
        let (r0, u0) = self.level_basis();
        if self.roll_deg == 0.0 {
            return (r0, u0);
        }
        let (s, c) = self.roll_deg.to_radians().sin_cos();
        // Counter-clockwise on screen: the scene turns, so the camera's
        // axes turn the other way.
        (r0 * c - u0 * s, r0 * s + u0 * c)
    }

    /// Rotate the scene by `deg` about a screen axis (right-hand rule:
    /// positive about z turns it counter-clockwise on screen). Any
    /// orientation results; yaw, pitch and roll are recovered from it, so
    /// mouse orbiting stays a turntable afterwards.
    pub fn rotate(&mut self, axis: ScreenAxis, deg: f64) {
        let (right, up) = self.basis();
        let back = self.to_eye();
        let a = match axis {
            ScreenAxis::X => right,
            ScreenAxis::Y => up,
            ScreenAxis::Z => back,
        };
        // The scene turns by +deg, so the camera frame turns by -deg.
        let q = glam::DQuat::from_axis_angle(a, -deg.to_radians());
        let (right, back) = (q * right, q * back);
        let face = back.abs().max_element() > 1.0 - 1e-9;
        self.set_frame(right, back);
        if axis != ScreenAxis::Z {
            self.snapped = face;
        }
    }

    /// Set the orientation from the screen right vector and the direction
    /// to the eye (the SpaceMouse turns the frame freely).
    pub fn set_frame_from(&mut self, right: DVec3, back: DVec3) {
        self.set_frame(right, back);
    }

    /// Yaw, pitch and roll from the screen right vector and the direction
    /// to the eye.
    fn set_frame(&mut self, right: DVec3, back: DVec3) {
        let back = back.normalize_or(DVec3::Z);
        if back.x.hypot(back.y) > 1e-9 {
            self.yaw_deg = back.y.atan2(back.x).to_degrees();
        }
        // atan2 keeps the precision near the poles, where asin loses it.
        self.pitch_deg = back.z.atan2(back.x.hypot(back.y)).to_degrees();
        let (r0, u0) = self.level_basis();
        let roll = (-right.dot(u0)).atan2(right.dot(r0)).to_degrees();
        self.roll_deg = if roll.abs() < 1e-9 { 0.0 } else { roll };
    }

    /// Turn the screen about the view direction by `deg` (the view cube's
    /// arrows send ±90).
    pub fn roll(&mut self, deg: f64) {
        self.rotate(ScreenAxis::Z, deg);
    }

    /// Interpolate from `a` to `b` at `t` (0..1) for the 250 ms flight to
    /// a view: the eye direction and the screen right turn on the shortest
    /// arc, target and distance move linearly; the projection is `b`'s.
    pub fn lerp(a: &Camera, b: &Camera, t: f64) -> Camera {
        let t = t.clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let frame = |c: &Camera| {
            let (r, u) = c.basis();
            glam::DQuat::from_mat3(&glam::DMat3::from_cols(r, u, c.to_eye()))
        };
        let q = frame(a).slerp(frame(b), t);
        let mut c = b.clone();
        let ta = DVec3::from(a.target);
        c.target = (ta + (DVec3::from(b.target) - ta) * t).into();
        c.distance = a.distance + (b.distance - a.distance) * t;
        c.yaw_deg = a.yaw_deg;
        c.set_frame(q * DVec3::X, q * DVec3::Z);
        // Snap to orthographic on arrival, not on take-off.
        c.snapped = a.snapped && b.snapped;
        if t >= 1.0 {
            return b.clone();
        }
        c
    }

    /// Whether `other` stands in the same place and looks the same way
    /// (the projection aside).
    pub fn looks_as(&self, other: &Camera) -> bool {
        let near = 1e-9 * self.distance.abs().max(other.distance.abs());
        self.eye().distance(other.eye()) <= near.max(1e-12 * self.eye().length())
            && self.to_eye().distance(other.to_eye()) < 1e-9
            && (self.roll_deg - other.roll_deg).abs() < 1e-6
    }

    pub fn eye(&self) -> DVec3 {
        DVec3::from(self.target) + self.to_eye() * self.distance
    }

    pub fn is_orthographic(&self) -> bool {
        match self.projection {
            Projection::Orthographic => true,
            Projection::Perspective => false,
            Projection::PerspectiveOrthoFaces => self.snapped,
        }
    }

    /// Half height of the view at the target distance.
    pub fn half_height(&self) -> f64 {
        self.distance * (0.5 * self.fov_deg.to_radians()).tan()
    }

    /// Frame `bounds` in a viewport of `aspect` (width / height): the box
    /// corners, seen from the current direction, fill the view with a
    /// margin. In perspective the camera also backs off by the depth of the
    /// box towards it, so near corners stay inside.
    pub fn fit(&mut self, bounds: &Bounds, aspect: f64) {
        if bounds.is_empty() {
            return;
        }
        let c = DVec3::from(bounds.center());
        self.target = c.into();
        let (right, up) = self.basis();
        let to_eye = self.to_eye();
        let (mut sx, mut sy, mut sz) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..8 {
            let p = DVec3::new(
                if i & 1 == 0 {
                    bounds.min[0]
                } else {
                    bounds.max[0]
                },
                if i & 2 == 0 {
                    bounds.min[1]
                } else {
                    bounds.max[1]
                },
                if i & 4 == 0 {
                    bounds.min[2]
                } else {
                    bounds.max[2]
                },
            ) - c;
            sx = sx.max(p.dot(right).abs());
            sy = sy.max(p.dot(up).abs());
            sz = sz.max(p.dot(to_eye));
        }
        let half = (sy.max(sx / aspect.max(1e-3)) * 1.1).max(1e-9);
        let tan = (0.5 * self.fov_deg.to_radians()).tan();
        // The orthographic size follows the distance, so both projections
        // share one distance; perspective adds the depth towards the eye.
        self.distance = half / tan + if self.is_orthographic() { 0.0 } else { sz };
    }

    pub fn set_standard(&mut self, view: StandardView) {
        let (y, p) = view.angles();
        self.yaw_deg = y;
        self.pitch_deg = p;
        self.roll_deg = 0.0;
        self.snapped = view.is_face();
    }

    /// The cube view the camera looks along, if it looks along one.
    pub fn standard(&self) -> Option<StandardView> {
        let d = self.to_eye();
        StandardView::cube()
            .into_iter()
            .find(|v| (v.direction() - d).length() < 1e-6)
    }

    /// Turn about the up axis by `dyaw` and tilt by `dpitch` degrees
    /// (turntable: the tilt stops at the poles).
    pub fn orbit(&mut self, dyaw: f64, dpitch: f64) {
        self.yaw_deg = (self.yaw_deg + dyaw).rem_euclid(360.0);
        if self.yaw_deg > 180.0 {
            self.yaw_deg -= 360.0;
        }
        self.pitch_deg = (self.pitch_deg + dpitch).clamp(-90.0, 90.0);
        self.snapped = false;
    }

    /// Turn by `dyaw` about the world axis `axis` (a unit vector), then
    /// tilt by `dpitch` about the screen right axis, with no stop.
    fn turn_and_tilt(&mut self, axis: DVec3, dyaw: f64, dpitch: f64) {
        let (right, _) = self.basis();
        let back = self.to_eye();
        let yaw = glam::DQuat::from_axis_angle(axis, dyaw.to_radians());
        let right = yaw * right;
        let q = glam::DQuat::from_axis_angle(right, -dpitch.to_radians()) * yaw;
        self.set_frame(right, q * back);
        self.snapped = false;
    }

    /// Free orbit, turntable-like and without the stop at the poles (as
    /// Blender's turntable does): turn by `dyaw` about the world up axis,
    /// then tilt by `dpitch` about the screen right axis. The tilt goes
    /// over the top and all the way round; once the view is upside down
    /// the turn is reversed, so a drag to the right still turns the model
    /// to the right on screen. Upright it is exactly [`Camera::orbit`].
    pub fn orbit_free(&mut self, dyaw: f64, dpitch: f64) {
        let axis = if self.upside_down() {
            -DVec3::Z
        } else {
            DVec3::Z
        };
        self.turn_and_tilt(axis, dyaw, dpitch);
    }

    /// Trackball: one turn about an axis in the screen plane, `dyaw` about
    /// the screen's up and `dpitch` about its right, as both are now (the
    /// two-axis valuator of Chen, Mountford and Sellen, SIGGRAPH 1988).
    pub fn orbit_trackball(&mut self, dyaw: f64, dpitch: f64) {
        let (right, up) = self.basis();
        let back = self.to_eye();
        let q = glam::DQuat::from_scaled_axis(up * dyaw.to_radians() - right * dpitch.to_radians());
        self.set_frame(q * right, q * back);
        self.snapped = false;
    }

    /// The world axis a sideways drag turns about for a style that takes
    /// it from the screen when the button goes down and keeps it until the
    /// button is let go; `None` for the other styles. It points up on the
    /// screen, so the model follows the pointer whichever way it lies.
    pub fn press_axis(&self, style: OrbitStyle) -> Option<[f64; 3]> {
        let up = self.basis().1;
        match style {
            OrbitStyle::ScreenAtPress => Some(up.into()),
            OrbitStyle::NearestAxis => {
                // Ties (a view from a corner) go to Z, then Y, whatever
                // the last digit says.
                let mut best = DVec3::Z;
                for a in [DVec3::Y, DVec3::X] {
                    if up.dot(a).abs() > up.dot(best).abs() + 1e-6 {
                        best = a;
                    }
                }
                Some((best * up.dot(best).signum()).into())
            }
            _ => None,
        }
    }

    /// The screen's up shows world down: the view went over a pole.
    pub fn upside_down(&self) -> bool {
        self.basis().1.z < 0.0
    }

    /// Yaw and pitch, in degrees, of a mouse orbit drag of `dx`, `dy`
    /// pixels (y down) at `speed` degrees per pixel. The turntable's yaw
    /// and pitch are about the level frame, so the drag is turned back by
    /// the roll and the scene follows the pointer on a rolled screen. The
    /// other styles already tilt about the screen's right axis, so they
    /// take the drag as it is; turning it by the roll there (180 degrees
    /// once over a pole) would send the view straight back over the pole.
    pub fn drag_orbit(&self, style: OrbitStyle, dx: f64, dy: f64, speed: f64) -> (f64, f64) {
        let up = -dy;
        let (lx, lup) = match style {
            OrbitStyle::Free
            | OrbitStyle::ScreenAtPress
            | OrbitStyle::NearestAxis
            | OrbitStyle::Trackball => (dx, up),
            OrbitStyle::Turntable => {
                let (s, c) = self.roll_deg.to_radians().sin_cos();
                (dx * c + up * s, -dx * s + up * c)
            }
        };
        (-lx * speed, -lup * speed)
    }

    /// Orbit in the given style. `axis` is the turning axis of a drag
    /// under way ([`Camera::press_axis`] at its start); without it a style
    /// that needs one takes it from the view as it is now.
    pub fn orbit_with(
        &mut self,
        style: OrbitStyle,
        axis: Option<[f64; 3]>,
        dyaw: f64,
        dpitch: f64,
    ) {
        match style {
            OrbitStyle::Free => self.orbit_free(dyaw, dpitch),
            OrbitStyle::Turntable => self.orbit(dyaw, dpitch),
            OrbitStyle::Trackball => self.orbit_trackball(dyaw, dpitch),
            OrbitStyle::ScreenAtPress | OrbitStyle::NearestAxis => {
                let axis = axis
                    .or_else(|| self.press_axis(style))
                    .and_then(|a| DVec3::from(a).try_normalize())
                    .unwrap_or(DVec3::Z);
                self.turn_and_tilt(axis, dyaw, dpitch);
            }
        }
    }

    /// Orbit as [`Camera::orbit_with`], about the world point `pivot`
    /// instead of the target (UI spec: the camera orbits about the point
    /// under the cursor). Eye and target turn rigidly about the pivot, so
    /// the pivot stays where it is on the screen.
    pub fn orbit_about(
        &mut self,
        style: OrbitStyle,
        axis: Option<[f64; 3]>,
        dyaw: f64,
        dpitch: f64,
        pivot: [f64; 3],
    ) {
        let frame = |c: &Camera| {
            let (r, u) = c.basis();
            glam::DMat3::from_cols(r, u, c.to_eye())
        };
        let before = frame(self);
        self.orbit_with(style, axis, dyaw, dpitch);
        // The turn that took the old frame to the new one.
        let q = frame(self) * before.transpose();
        let p = DVec3::from(pivot);
        self.target = (p + q * (DVec3::from(self.target) - p)).into();
    }

    /// Move the view by a drag of `dx`, `dy` pixels in a viewport `height`
    /// pixels high: the scene follows the pointer.
    pub fn pan(&mut self, dx: f64, dy: f64, height: f64) {
        let per_px = 2.0 * self.half_height() / height.max(1.0);
        let (right, up) = self.basis();
        let t = DVec3::from(self.target) - right * dx * per_px + up * dy * per_px;
        self.target = t.into();
    }

    /// Zoom by `factor` (below 1 moves closer). With `cursor` in normalised
    /// device coordinates (-1..1, y up), the point under it stays put.
    pub fn zoom(&mut self, factor: f64, cursor: Option<[f64; 2]>, aspect: f64) {
        let factor = factor.clamp(1e-3, 1e3);
        if let Some([x, y]) = cursor {
            let (right, up) = self.basis();
            let hh = self.half_height();
            let p = DVec3::from(self.target) + right * x * hh * aspect + up * y * hh;
            let t = p + (DVec3::from(self.target) - p) * factor;
            self.target = t.into();
        }
        self.distance = (self.distance * factor).max(1e-9);
    }

    /// Zoom into the box with corners `a` and `b` in normalised device
    /// coordinates (-1..1, y up) of a viewport of `aspect` (the rubber-band
    /// zoom): the box centre moves to the screen centre and the box grows
    /// until its longer side, relative to the view, fills the view; the
    /// whole box stays visible. In perspective the zoom works at the depth
    /// of `surface`, a world point seen inside the box (the mesh under it),
    /// so the part of the mesh in the box fills the view; without one, or
    /// in orthographic projection, at the target's depth. Returns the
    /// factor the distance was scaled by.
    pub fn zoom_box(
        &mut self,
        a: [f64; 2],
        b: [f64; 2],
        aspect: f64,
        surface: Option<[f64; 3]>,
    ) -> f64 {
        if !self.is_orthographic()
            && let Some(p) = surface
        {
            // Move the target along the view axis to the point's depth;
            // the eye, and so the picture, stays where it is.
            let fwd = -self.to_eye();
            let eye = self.eye();
            let d = (DVec3::from(p) - eye).dot(fwd);
            if d.is_finite() && d > self.distance * 1e-6 {
                self.target = (eye + fwd * d).into();
                self.distance = d;
            }
        }
        let c = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        let (right, up) = self.basis();
        let hh = self.half_height();
        let t = DVec3::from(self.target) + right * c[0] * hh * aspect + up * c[1] * hh;
        self.target = t.into();
        let share = (0.5 * (a[0] - b[0]).abs()).max(0.5 * (a[1] - b[1]).abs());
        let factor = share.clamp(1e-6, 1e3);
        self.distance = (self.distance * factor).max(1e-9);
        factor
    }

    /// World point `p` in normalised device coordinates (-1..1, y up) of
    /// the frame for a scene about `origin` of `radius`; `None` behind
    /// the eye.
    pub fn project(
        &self,
        origin: [f64; 3],
        radius: f64,
        aspect: f64,
        p: [f64; 3],
    ) -> Option<[f64; 2]> {
        let f = self.frame(origin, radius, aspect);
        let q = DVec4::new(p[0] - origin[0], p[1] - origin[1], p[2] - origin[2], 1.0);
        let c = f.view_proj.as_dmat4() * q;
        (c.w > 1e-12).then_some([c.x / c.w, c.y / c.w])
    }

    /// [`Camera::project`] for many points: the frame is built once.
    pub fn projector(
        &self,
        origin: [f64; 3],
        radius: f64,
        aspect: f64,
    ) -> impl Fn([f64; 3]) -> Option<[f64; 2]> + use<> {
        let m = self.frame(origin, radius, aspect).view_proj.as_dmat4();
        move |p| {
            let q = DVec4::new(p[0] - origin[0], p[1] - origin[1], p[2] - origin[2], 1.0);
            let c = m * q;
            (c.w > 1e-12).then_some([c.x / c.w, c.y / c.w])
        }
    }

    /// The ray under the point `ndc` (-1..1, y up) of a viewport of
    /// `aspect`: its start and unit direction, in world coordinates. In
    /// orthographic projection the rays are parallel and start behind the
    /// scene; in perspective they start at the eye.
    pub fn ray(&self, ndc: [f64; 2], aspect: f64) -> (DVec3, DVec3) {
        let (right, up) = self.basis();
        let hh = self.half_height();
        let t = DVec3::from(self.target);
        let on_target = t + right * ndc[0] * hh * aspect + up * ndc[1] * hh;
        let to_eye = self.to_eye();
        if self.is_orthographic() {
            (on_target + to_eye * self.distance, -to_eye)
        } else {
            let eye = self.eye();
            (eye, (on_target - eye).normalize_or(-to_eye))
        }
    }

    /// View-projection relative to `origin`, for a scene of `radius` about
    /// it, in a viewport of `aspect`. Depth runs 0..1 (wgpu).
    pub fn frame(&self, origin: [f64; 3], radius: f64, aspect: f64) -> Frame {
        self.frame_reaching(origin, radius, radius, aspect)
    }

    /// [`Camera::frame`] whose depth range also takes in what stands as
    /// far as `reach` from `origin` (an added geometry larger than the
    /// mesh). The near plane of perspective stays as for `radius`, which
    /// keeps the depth's precision on the mesh.
    pub fn frame_reaching(&self, origin: [f64; 3], radius: f64, reach: f64, aspect: f64) -> Frame {
        let o = DVec3::from(origin);
        let target = DVec3::from(self.target) - o;
        let eye = target + self.to_eye() * self.distance;
        let (_, up) = self.basis();
        let view = look_at_rh(eye, target, up);
        let span = radius.max(1e-9) + (target.length());
        let far = self.distance + 2.0 * span;
        let wide = reach.max(radius).max(1e-9) + (target.length());
        let farthest = self.distance + 2.0 * wide;
        let aspect = aspect.max(1e-3);
        let ortho = self.is_orthographic();
        let proj = if ortho {
            let hh = self.half_height();
            orthographic_rh(
                -hh * aspect,
                hh * aspect,
                -hh,
                hh,
                self.distance - 2.0 * wide,
                farthest,
            )
        } else {
            let near = (self.distance - 2.0 * span).max(far * 1e-5);
            perspective_rh(self.fov_deg.to_radians(), aspect, near, farthest)
        };
        let to_eye = self.to_eye();
        let (right, up) = self.basis();
        let light = (to_eye + up * 0.55 - right * 0.35).normalize_or(to_eye);
        Frame {
            view_proj: (proj * view).as_mat4(),
            eye: eye.as_vec3().into(),
            to_eye: to_eye.as_vec3().into(),
            light: light.as_vec3().into(),
            right: right.as_vec3().into(),
            up: up.as_vec3().into(),
            orthographic: ortho,
        }
    }
}

/// Right-handed view matrix (camera looks down -Z).
fn look_at_rh(eye: DVec3, target: DVec3, up: DVec3) -> DMat4 {
    let f = (target - eye).normalize_or(DVec3::NEG_Z);
    let s = f.cross(up).normalize_or(DVec3::X);
    let u = s.cross(f);
    DMat4::from_cols(
        DVec4::new(s.x, u.x, -f.x, 0.0),
        DVec4::new(s.y, u.y, -f.y, 0.0),
        DVec4::new(s.z, u.z, -f.z, 0.0),
        DVec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed perspective with depth 0..1.
fn perspective_rh(fov_y: f64, aspect: f64, near: f64, far: f64) -> DMat4 {
    let h = 1.0 / (0.5 * fov_y).tan();
    let r = far / (near - far);
    DMat4::from_cols(
        DVec4::new(h / aspect, 0.0, 0.0, 0.0),
        DVec4::new(0.0, h, 0.0, 0.0),
        DVec4::new(0.0, 0.0, r, -1.0),
        DVec4::new(0.0, 0.0, r * near, 0.0),
    )
}

/// Right-handed orthographic projection with depth 0..1.
fn orthographic_rh(l: f64, r: f64, b: f64, t: f64, near: f64, far: f64) -> DMat4 {
    let d = 1.0 / (near - far);
    DMat4::from_cols(
        DVec4::new(2.0 / (r - l), 0.0, 0.0, 0.0),
        DVec4::new(0.0, 2.0 / (t - b), 0.0, 0.0),
        DVec4::new(0.0, 0.0, d, 0.0),
        DVec4::new(-(r + l) / (r - l), -(t + b) / (t - b), d * near, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: orbiting about a pivot keeps the pivot where it is on
    /// the screen and its distance to the eye, and turns the view like a
    /// plain orbit; with the pivot at the target it is a plain orbit, in
    /// every orbit style. Breaks when the target is not turned with the
    /// eye (the pivot would slide across the screen); the plain orbit
    /// tests do not move the target.
    #[test]
    fn orbit_about_keeps_the_pivot_in_place() {
        for style in OrbitStyle::ALL {
            let mut c = Camera::default();
            c.set_standard(StandardView::ISO);
            c.roll(30.0);
            let pivot = [0.7, -0.4, 0.3];
            let screen = |c: &Camera| {
                let (r, u) = c.basis();
                let d = DVec3::from(pivot) - c.eye();
                (d.dot(r), d.dot(u), d.dot(-c.to_eye()))
            };
            let before = screen(&c);
            let mut plain = c.clone();
            plain.orbit_with(style, None, 25.0, -10.0);
            c.orbit_about(style, None, 25.0, -10.0, pivot);
            let after = screen(&c);
            assert!((before.0 - after.0).abs() < 1e-9, "{before:?} {after:?}");
            assert!((before.1 - after.1).abs() < 1e-9);
            assert!((before.2 - after.2).abs() < 1e-9);
            assert_eq!((c.yaw_deg, c.pitch_deg), (plain.yaw_deg, plain.pitch_deg));
            let mut t = plain.clone();
            let mut u = plain.clone();
            t.orbit_with(style, None, -5.0, 5.0);
            u.orbit_about(style, None, -5.0, 5.0, u.target);
            assert!((DVec3::from(t.target) - DVec3::from(u.target)).length() < 1e-12);
        }
    }

    /// Invariant: the free orbit tilts over the pole and all the way round:
    /// each step turns the eye and the screen up by the step angle, with
    /// no flip at the pole, and 360 degrees come back to the start. It is
    /// the turntable's turn and tilt while upright, and a drag to the
    /// right still turns the model to the right once the view is upside
    /// down. Breaks when the tilt is clamped at +-90 degrees
    /// (the eye stops at the pole) or the up vector jumps there.
    #[test]
    fn free_orbit_crosses_the_pole() {
        let mut c = Camera {
            yaw_deg: 30.0,
            pitch_deg: 75.0,
            ..Camera::default()
        };
        let start = (c.to_eye(), c.basis());
        let step: f64 = 15.0;
        let cos = step.to_radians().cos();
        let mut over = false;
        for _ in 0..24 {
            let (e0, (r0, u0)) = (c.to_eye(), c.basis());
            c.orbit_free(0.0, step);
            let (e1, (r1, u1)) = (c.to_eye(), c.basis());
            assert!((e0.dot(e1) - cos).abs() < 1e-9, "eye {e0} -> {e1}");
            assert!((u0.dot(u1) - cos).abs() < 1e-9, "up {u0} -> {u1}");
            assert!((r0.dot(r1) - 1.0).abs() < 1e-9, "right {r0} -> {r1}");
            over |= u1.z < 0.0;
        }
        assert!(over, "the view never went upside down");
        let (e, (r, u)) = (c.to_eye(), c.basis());
        assert!((e - start.0).length() < 1e-9);
        assert!((r - start.1.0).length() < 1e-9);
        assert!((u - start.1.1).length() < 1e-9);

        // Upright it is the turntable, turn and tilt alike.
        for (dy, dp) in [(7.0, 0.0), (0.0, -6.0), (0.0, 6.0), (20.0, -9.0)] {
            let mut a = Camera::default();
            a.set_standard(StandardView::ISO);
            let mut b = a.clone();
            a.orbit(dy, dp);
            b.orbit_free(dy, dp);
            assert!((a.to_eye() - b.to_eye()).length() < 1e-9, "{dy} {dp}");
        }

        // Upside down a drag to the right still turns the model to the
        // right on screen: the point nearest the viewer moves the same
        // way as when upright.
        let slide = |c: &mut Camera| {
            let p = c.to_eye() * 0.5;
            let x0 = p.dot(c.basis().0);
            c.orbit_free(5.0, 0.0);
            p.dot(c.basis().0) - x0
        };
        let mut up = Camera {
            pitch_deg: 30.0,
            ..Camera::default()
        };
        let mut down = up.clone();
        down.orbit_free(0.0, 120.0);
        assert!(down.basis().1.z < 0.0, "not upside down");
        let (a, b) = (slide(&mut up), slide(&mut down));
        assert!(a * b > 0.0 && a.abs() > 1e-6, "{a} {b}");
    }

    /// Invariant: the styles that take their axis at the press turn about
    /// it for the whole drag. ScreenAtPress: a sideways drag leaves the
    /// axis that pointed up at the press pointing up, wherever the view
    /// starts, and turning sideways after tilting still turns about it
    /// (the near side does not roll). NearestAxis: that axis is X, Y or Z
    /// with its sign, the one nearest to the screen's up. Breaks when the
    /// axis is read again at every step (the trackball) or is the world's
    /// up (the free orbit).
    #[test]
    fn press_axis_holds_for_the_drag() {
        let mut c = Camera::default();
        c.orbit_free(40.0, 35.0);
        c.roll(25.0);
        let up = c.basis().1;
        let axis = c.press_axis(OrbitStyle::ScreenAtPress);
        assert_eq!(axis.map(DVec3::from), Some(up));
        for (dy, dp) in [(70.0, 0.0), (0.0, 30.0), (-110.0, 0.0), (0.0, -30.0)] {
            c.orbit_with(OrbitStyle::ScreenAtPress, axis, dy, dp);
            // No part of the axis points sideways: it stays upright.
            assert!(c.basis().0.dot(up).abs() < 1e-9, "{dy} {dp}");
        }
        assert!((c.basis().1 - up).length() < 1e-9, "level again");
        assert!(c.basis().1.z < 0.99, "not the world's up");
        // The trackball does tip it over, by the same drags.
        let mut t = Camera::default();
        let up = t.basis().1;
        for (dy, dp) in [(70.0, 0.0), (0.0, 30.0), (-110.0, 0.0), (0.0, -30.0)] {
            t.orbit_trackball(dy, dp);
        }
        assert!(t.basis().0.dot(up).abs() > 0.1);

        let near = |v: StandardView, roll: f64| {
            let mut c = Camera::default();
            c.set_standard(v);
            c.roll(roll);
            c.press_axis(OrbitStyle::NearestAxis)
        };
        assert_eq!(near(StandardView::ISO, 0.0), Some([0.0, 0.0, 1.0]));
        assert_eq!(near(StandardView::FRONT, 180.0), Some([0.0, 0.0, -1.0]));
        // From the top the back of the model is up on the screen.
        assert_eq!(near(StandardView::TOP, 0.0), Some([0.0, 1.0, 0.0]));
        assert_eq!(Camera::default().press_axis(OrbitStyle::Free), None);
    }

    fn unit_box() -> Bounds {
        Bounds {
            min: [0.0; 3],
            max: [1.0; 3],
        }
    }

    /// Invariant: `ray` and `project` agree in both projections: a point
    /// projected to the screen lies on the ray cast back through that
    /// screen point. Picking casts these rays and the clip gizmo projects
    /// points, so a mismatch would pick beside the cursor.
    #[test]
    fn rays_go_through_projected_points() {
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let mut c = Camera {
                projection: proj,
                ..Camera::default()
            };
            c.fit(&unit_box(), 1.6);
            c.orbit(23.0, -11.0);
            let origin = [0.5; 3];
            for p in [[0.1, 0.9, 0.3], [1.0, 0.0, 1.0], [0.5, 0.5, 0.5]] {
                let ndc = c.project(origin, 0.87, 1.6, p).unwrap();
                let (o, d) = c.ray(ndc, 1.6);
                let v = DVec3::from(p) - o;
                let off = (v - d * v.dot(d)).length();
                assert!(off < 1e-5, "{proj:?} {p:?}: {off}");
            }
        }
    }

    /// Invariant: the default mode snaps to orthographic on a face view and
    /// returns to perspective on the next orbit (decided 2026-11-23).
    #[test]
    fn perspective_with_orthographic_faces() {
        let mut c = Camera::default();
        assert!(!c.is_orthographic());
        c.set_standard(StandardView::FRONT);
        assert!(c.is_orthographic());
        c.orbit(5.0, 0.0);
        assert!(!c.is_orthographic());
        c.set_standard(StandardView::ISO);
        assert!(!c.is_orthographic());
    }

    fn close(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-9
    }

    /// Invariant: the 26 cube views have 26 distinct names that parse
    /// back (parts in any order), each looks along its own direction, and
    /// only the six faces snap. Unknown parts and repeated axes fail.
    #[test]
    fn the_26_cube_views() {
        let all = StandardView::cube();
        assert_eq!(all.len(), 26);
        let mut names: Vec<String> = all.iter().map(|v| v.name()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 26);
        assert_eq!(all.iter().filter(|v| v.is_face()).count(), 6);
        for v in all {
            assert_eq!(StandardView::parse(&v.name()), Some(v));
            let mut c = Camera::default();
            c.set_standard(v);
            assert!(close(c.to_eye(), v.direction()), "{}", v.name());
            assert_eq!(c.standard(), Some(v));
            let (right, up) = c.basis();
            assert!(right.is_finite() && up.is_finite());
            assert!(right.z.abs() < 1e-12, "{}: horizon tilted", v.name());
        }
        assert_eq!(
            StandardView::parse("top_right_front"),
            StandardView::parse("front_right_top")
        );
        assert_eq!(StandardView::parse("iso"), Some(StandardView::ISO));
        assert_eq!(StandardView::ISO.name(), "front_right_top");
        for bad in ["", "up", "front_back", "top_top", "front__top"] {
            assert_eq!(StandardView::parse(bad), None, "{bad}");
        }
        let (yaw, pitch) = StandardView::TOP.angles();
        assert_eq!((yaw, pitch), (-90.0, 90.0));
    }

    /// Invariant: view.rotate turns the scene about the screen axes by the
    /// right-hand rule. From the front, +90 about x shows the top (and
    /// stays a snapped face); +90 about z puts the world X axis up on the
    /// screen; four quarter turns, or a turn and its inverse, come back.
    #[test]
    fn rotate_about_screen_axes() {
        let mut c = Camera::default();
        c.set_standard(StandardView::FRONT);
        c.rotate(ScreenAxis::X, 90.0);
        assert!(close(c.to_eye(), DVec3::Z));
        assert!(c.is_orthographic());
        let (right, up) = c.basis();
        assert!(close(right, DVec3::X) && close(up, DVec3::Y));

        c.set_standard(StandardView::FRONT);
        c.rotate(ScreenAxis::Z, 90.0);
        let (right, up) = c.basis();
        assert!(
            close(right, DVec3::NEG_Z) && close(up, DVec3::X),
            "{right} {up}"
        );
        assert!((c.roll_deg - 90.0).abs() < 1e-9);
        assert!(c.is_orthographic(), "a roll keeps the face");

        c.set_standard(StandardView::ISO);
        let start = (c.to_eye(), c.basis());
        for axis in [ScreenAxis::X, ScreenAxis::Y, ScreenAxis::Z] {
            for _ in 0..4 {
                c.rotate(axis, 90.0);
            }
            c.rotate(axis, 37.0);
            c.rotate(axis, -37.0);
            assert!(close(c.to_eye(), start.0), "{axis:?}");
            assert!(close(c.basis().0, start.1.0) && close(c.basis().1, start.1.1));
        }
        c.rotate(ScreenAxis::Y, 30.0);
        assert!(!c.is_orthographic());
    }

    /// Invariant: the flight starts at `a`, ends exactly at `b`, keeps the
    /// screen axes orthonormal on the way, and snaps to orthographic only
    /// on arrival.
    #[test]
    fn flight_between_views() {
        let mut a = Camera::default();
        a.set_standard(StandardView::ISO);
        a.distance = 3.0;
        let mut b = a.clone();
        b.set_standard(StandardView::TOP);
        b.roll(90.0);
        b.distance = 5.0;
        let s = Camera::lerp(&a, &b, 0.0);
        assert!(close(s.to_eye(), a.to_eye()) && (s.distance - 3.0).abs() < 1e-9);
        assert_eq!(Camera::lerp(&a, &b, 1.0), b);
        let m = Camera::lerp(&a, &b, 0.5);
        let (r, u) = m.basis();
        assert!((r.length() - 1.0).abs() < 1e-9 && r.dot(u).abs() < 1e-9);
        assert!(r.dot(m.to_eye()).abs() < 1e-9);
        assert!(!m.is_orthographic());
        assert!(b.is_orthographic());
    }

    /// Invariant: after a fit every corner of the box projects inside the
    /// viewport, in both projections and for wide and tall viewports.
    #[test]
    fn fit_keeps_the_box_in_view() {
        for aspect in [0.5, 1.0, 2.0] {
            for proj in [Projection::Orthographic, Projection::Perspective] {
                let mut c = Camera {
                    projection: proj,
                    ..Camera::default()
                };
                c.fit(&unit_box(), aspect);
                let f = c.frame([0.5; 3], 0.87, aspect);
                for i in 0..8 {
                    let p = glam::Vec3::new(
                        (i & 1) as f32 - 0.5,
                        ((i >> 1) & 1) as f32 - 0.5,
                        ((i >> 2) & 1) as f32 - 0.5,
                    );
                    let q = f.view_proj.project_point3(p);
                    assert!(q.x.abs() < 1.0 && q.y.abs() < 1.0, "{proj:?} {aspect}: {q}");
                    assert!(q.z > 0.0 && q.z < 1.0);
                }
            }
        }
    }

    /// Invariant: a zoom towards the cursor keeps the point under the
    /// cursor fixed on screen.
    #[test]
    fn zoom_to_cursor_keeps_the_point() {
        let mut c = Camera::default();
        c.fit(&unit_box(), 1.5);
        let (right, up) = c.basis();
        let hh = c.half_height();
        let p = DVec3::from(c.target) + right * 0.4 * hh * 1.5 + up * -0.3 * hh;
        c.zoom(0.5, Some([0.4, -0.3]), 1.5);
        let f = c.frame([0.0; 3], 1.0, 1.5);
        let q = f.view_proj.project_point3(p.as_vec3());
        assert!((q.x - 0.4).abs() < 1e-4 && (q.y + 0.3).abs() < 1e-4, "{q}");
    }

    /// Invariant: a box zoom puts the box's corners on the edges of the
    /// view: the longer side (relative to the view) touches two edges,
    /// the box centre lands on the screen centre, in both projections and
    /// at the depth of the surface point given. Breaks if the centre is
    /// not panned to, or the factor uses the shorter side (the box would
    /// be cut). No other test zooms to a box.
    #[test]
    fn zoom_box_frames_the_box() {
        for ortho in [false, true] {
            let mut c = Camera {
                projection: if ortho {
                    Projection::Orthographic
                } else {
                    Projection::Perspective
                },
                ..Camera::default()
            };
            c.fit(&unit_box(), 1.5);
            let aspect = 1.5;
            // A point of the scene off the target plane, inside the box.
            let (a, b) = ([0.1, -0.5], [0.5, -0.1]);
            let centre = [0.3, -0.3];
            let (start, dir) = c.ray(centre, aspect);
            let target_depth = (DVec3::from(c.target) - c.eye()).dot(-c.to_eye());
            let along = if ortho {
                c.distance * 0.7
            } else {
                target_depth * 0.8
            };
            let surface = start + dir * along;
            let corner = |c: &Camera, ndc: [f64; 2]| {
                let (o, d) = c.ray(ndc, aspect);
                // The corner's ray at the depth of the surface point.
                let depth = (surface - o).dot(-c.to_eye()) / d.dot(-c.to_eye());
                o + d * depth
            };
            let (pa, pb) = (corner(&c, a), corner(&c, b));
            let f = c.zoom_box(a, b, aspect, Some(surface.into()));
            assert!((f - 0.2).abs() < 1e-12, "{f}");
            let fr = c.frame([0.0; 3], 1.0, aspect);
            let qa = fr.view_proj.project_point3(pa.as_vec3());
            let qb = fr.view_proj.project_point3(pb.as_vec3());
            let qc = fr.view_proj.project_point3(surface.as_vec3());
            assert!(
                qc.x.abs() < 1e-4 && qc.y.abs() < 1e-4,
                "{ortho}: centre {qc}"
            );
            // Equal width and height in NDC: the 0.4 x 0.4 box fills both.
            assert!(
                (qa.x + 1.0).abs() < 1e-4 && (qb.x - 1.0).abs() < 1e-4,
                "{ortho}: {qa} {qb}"
            );
            assert!(
                (qa.y + 1.0).abs() < 1e-4 && (qb.y - 1.0).abs() < 1e-4,
                "{ortho}: {qa} {qb}"
            );
        }
    }

    /// Invariant: a wide flat box fills the width and stays whole: its
    /// height is less than the view's.
    #[test]
    fn zoom_box_keeps_the_whole_box() {
        let mut c = Camera {
            projection: Projection::Orthographic,
            ..Camera::default()
        };
        let d0 = c.distance;
        let f = c.zoom_box([-0.8, 0.0], [0.0, 0.2], 1.0, None);
        assert!((f - 0.4).abs() < 1e-12);
        assert!((c.distance - d0 * 0.4).abs() < 1e-9);
    }

    /// Invariant: dragging right moves the scene right (the target moves
    /// left), and the top view looks straight down with a valid up.
    #[test]
    fn pan_follows_the_pointer_and_top_is_stable() {
        let mut c = Camera::default();
        c.set_standard(StandardView::FRONT);
        c.pan(10.0, 0.0, 100.0);
        assert!(c.target[0] < 0.0);
        c.set_standard(StandardView::TOP);
        let (right, up) = c.basis();
        assert!(right.is_finite() && up.is_finite());
        assert!((c.to_eye() - DVec3::Z).length() < 1e-9);
    }
}
