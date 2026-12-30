//! The SpaceMouse: its settings (`[spacemouse]` in settings.toml) and the
//! camera motion of one step of the puck.
//!
//! The puck's six axes come in the puck frame of `murmel-input` (x right,
//! y up, z towards you; rotations by the right-hand rule), scaled to -1..1.
//! In object mode (the default, the maintainer's card of 2026-11-29) the
//! model follows the cap: slide it right and the model moves right, pull
//! it towards you and the model comes closer, twist and tilt it and the
//! model turns the same way about the pivot. Camera mode moves the eye
//! instead, as if you held the camera: every direction is reversed and
//! the turns are about the eye.
//!
//! Speeds are per second at full deflection, so the motion does not
//! depend on the frame rate. The buttons are keys of the command table
//! (`SpaceMouse1`, `SpaceMouse2`, …, see [`crate::keys`]), so they are
//! bound, shown and checked for clashes like any shortcut.

use glam::{DMat3, DQuat, DVec3};
use serde::{Deserialize, Serialize};

use crate::camera::Camera;

/// How the window's link to the SpaceMouse went (`spacemouse.status`),
/// so a puck that does not answer can be told from one that was never
/// reached.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Link {
    /// Connections made since the window started: the first, the
    /// automatic retries and each `spacemouse.reconnect`.
    pub attempts: u32,
    /// The source of the last one (`driver` or `hid`), if it started.
    pub source: Option<String>,
    /// Whether the device has been heard from since the last one (an
    /// event, or the driver naming its device).
    pub heard: bool,
    /// Why the last one failed, if it did.
    pub problem: Option<String>,
}

/// Object mode or camera mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The model follows the cap.
    #[default]
    Object,
    /// The eye follows the cap.
    Camera,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Object => "object",
            Mode::Camera => "camera",
        }
    }
}

/// What the turns are about in object mode: the point of the model under
/// the cursor as a gesture starts (the default, as a mouse orbit; the
/// maintainer's card of 2026-11-29), or always the centre of the faces
/// shown. Over empty space, or with the cursor outside the view, the
/// cursor choice turns about the centre too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pivot {
    #[default]
    Cursor,
    Centre,
}

impl Pivot {
    pub fn key(self) -> &'static str {
        match self {
            Pivot::Cursor => "cursor",
            Pivot::Centre => "centre",
        }
    }
}

/// The names of the six axes, in order.
pub const AXES: [&str; 6] = ["tx", "ty", "tz", "rx", "ry", "rz"];

/// One axis: on or off, reversed or not, and its own speed (times the
/// speeds of its kind; so tilting can be slower than twisting).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub invert: bool,
    #[serde(default = "one")]
    pub speed: f64,
}

fn yes() -> bool {
    true
}

impl Default for Axis {
    fn default() -> Self {
        Self {
            enabled: true,
            invert: false,
            speed: 1.0,
        }
    }
}

/// The limits of the speeds.
pub const SPEED_MIN: f64 = 0.1;
pub const SPEED_MAX: f64 = 10.0;
/// The largest dead zone, as a share of full deflection.
pub const DEAD_ZONE_MAX: f64 = 0.5;

/// `[spacemouse]` in settings.toml.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceMouse {
    /// Off: the window ignores the device.
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub mode: Mode,
    /// What the turns are about; with the cursor, a pull or push also
    /// zooms towards it while Zoom to cursor (navigation) is on.
    #[serde(default)]
    pub pivot: Pivot,
    /// All motion, then each kind of it.
    #[serde(default = "one")]
    pub speed: f64,
    #[serde(default = "one")]
    pub pan_speed: f64,
    #[serde(default = "one")]
    pub zoom_speed: f64,
    #[serde(default = "one")]
    pub turn_speed: f64,
    /// Deflection below this share of full scale counts as rest.
    #[serde(default = "dead_zone")]
    pub dead_zone: f64,
    /// Only the strongest axis moves.
    #[serde(default)]
    pub dominant: bool,
    #[serde(default)]
    pub tx: Axis,
    #[serde(default)]
    pub ty: Axis,
    #[serde(default)]
    pub tz: Axis,
    #[serde(default)]
    pub rx: Axis,
    #[serde(default)]
    pub ry: Axis,
    #[serde(default)]
    pub rz: Axis,
}

fn one() -> f64 {
    1.0
}

fn dead_zone() -> f64 {
    0.05
}

impl Default for SpaceMouse {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: Mode::Object,
            pivot: Pivot::Cursor,
            speed: 1.0,
            pan_speed: 1.0,
            zoom_speed: 1.0,
            turn_speed: 1.0,
            dead_zone: dead_zone(),
            dominant: false,
            tx: Axis::default(),
            ty: Axis::default(),
            tz: Axis::default(),
            rx: Axis::default(),
            ry: Axis::default(),
            rz: Axis::default(),
        }
    }
}

/// View heights per second a full slide moves the model.
const PAN_RATE: f64 = 1.0;
/// e-folds of distance per second a full pull or push zooms.
const ZOOM_RATE: f64 = 1.2;
/// Degrees per second a full twist or tilt turns the model.
const TURN_RATE: f64 = 120.0;
/// Seconds a ride along a streamline moves on in a second of a full pull.
const RIDE_RATE: f64 = 3.0;

impl SpaceMouse {
    pub fn is_default(&self) -> bool {
        *self == SpaceMouse::default()
    }

    pub fn axes(&self) -> [Axis; 6] {
        [self.tx, self.ty, self.tz, self.rx, self.ry, self.rz]
    }

    pub fn axis_mut(&mut self, name: &str) -> Option<&mut Axis> {
        Some(match name {
            "tx" => &mut self.tx,
            "ty" => &mut self.ty,
            "tz" => &mut self.tz,
            "rx" => &mut self.rx,
            "ry" => &mut self.ry,
            "rz" => &mut self.rz,
            _ => return None,
        })
    }

    /// Check the ranges (a hand-edited file, or a tool's input).
    pub fn check(&self) -> Result<(), String> {
        for (name, v) in [
            ("speed", self.speed),
            ("pan_speed", self.pan_speed),
            ("zoom_speed", self.zoom_speed),
            ("turn_speed", self.turn_speed),
        ] {
            if !(SPEED_MIN..=SPEED_MAX).contains(&v) {
                return Err(format!("{name} must be {SPEED_MIN} to {SPEED_MAX}"));
            }
        }
        if !(0.0..=DEAD_ZONE_MAX).contains(&self.dead_zone) {
            return Err(format!("dead_zone must be 0 to {DEAD_ZONE_MAX}"));
        }
        for (name, a) in AXES.iter().zip(self.axes()) {
            if !(SPEED_MIN..=SPEED_MAX).contains(&a.speed) {
                return Err(format!("{name} speed must be {SPEED_MIN} to {SPEED_MAX}"));
            }
        }
        Ok(())
    }

    /// The axes after the dead zone, the axis switches, reversing and the
    /// dominant-axis rule, with a response that is gentle near rest (the
    /// first part of the travel moves slowly, for fine positioning), each
    /// times its own speed.
    pub fn shape(&self, raw: [f64; 6]) -> [f64; 6] {
        let dz = self.dead_zone.clamp(0.0, DEAD_ZONE_MAX);
        let mut a = [0.0; 6];
        for ((out, v), ax) in a.iter_mut().zip(raw).zip(self.axes()) {
            if !ax.enabled || !v.is_finite() {
                continue;
            }
            let m = v.abs().min(1.0);
            if m <= dz {
                continue;
            }
            let m = (m - dz) / (1.0 - dz);
            let m = m * (0.3 + 0.7 * m);
            *out = if (v < 0.0) != ax.invert { -m } else { m };
        }
        if self.dominant {
            let (k, _) = a.iter().enumerate().fold((0, 0.0f64), |b, (i, v)| {
                if v.abs() > b.1 { (i, v.abs()) } else { b }
            });
            for (i, v) in a.iter_mut().enumerate() {
                if i != k {
                    *v = 0.0;
                }
            }
        }
        for (v, ax) in a.iter_mut().zip(self.axes()) {
            *v *= ax.speed;
        }
        a
    }

    /// What `dt` seconds with the puck at `raw` do during a ride along a
    /// streamline: how far the head turns (to the left and up, degrees)
    /// and how many seconds the ride moves on. As in the open view, the
    /// scene follows the cap in object mode and the eye in camera mode.
    pub fn ride(&self, raw: [f64; 6], dt: f64) -> ([f64; 2], f64) {
        let a = self.shape(raw);
        let k = match self.mode {
            Mode::Object => 1.0,
            Mode::Camera => -1.0,
        } * self.speed
            * dt.clamp(0.0, 0.1);
        let turn = -TURN_RATE * self.turn_speed * k;
        (
            [a[4] * turn, a[3] * turn],
            a[2] * RIDE_RATE * self.zoom_speed * k,
        )
    }
}

/// Move `camera` by one step of `dt` seconds with the puck at `raw` (the
/// puck frame, -1..1), turning about `pivot` (in object mode; the eye in
/// camera mode). A pull or push in object mode zooms towards `cursor`
/// (normalised device coordinates, as `view.zoom`), or the target when
/// `None`. `aspect` is the viewport's width over height. Returns whether
/// the camera moved.
pub fn apply(
    camera: &mut Camera,
    raw: [f64; 6],
    dt: f64,
    s: &SpaceMouse,
    pivot: [f64; 3],
    cursor: Option<[f64; 2]>,
    aspect: f64,
) -> bool {
    let a = s.shape(raw);
    if a.iter().all(|v| *v == 0.0) || dt.is_nan() || dt <= 0.0 {
        return false;
    }
    let dt = dt.min(0.1);
    // Camera mode moves the eye, so everything goes the other way.
    let sign = match s.mode {
        Mode::Object => 1.0,
        Mode::Camera => -1.0,
    };
    let (right, up) = camera.basis();
    let back = camera.to_eye();
    // Turns: the model turns by +angle about each screen axis.
    let turn = TURN_RATE * s.speed * s.turn_speed * dt * sign;
    let (rx, ry, rz) = (a[3] * turn, a[4] * turn, a[5] * turn);
    if rx != 0.0 || ry != 0.0 || rz != 0.0 {
        let p = match s.mode {
            Mode::Object => DVec3::from(pivot),
            Mode::Camera => camera.eye(),
        };
        let q = DQuat::from_axis_angle(right, rx.to_radians())
            * DQuat::from_axis_angle(up, ry.to_radians())
            * DQuat::from_axis_angle(back, rz.to_radians());
        // The scene turns by q, so the camera turns by its inverse about p.
        let inv = q.inverse();
        let eye = p + inv * (camera.eye() - p);
        let target = p + inv * (DVec3::from(camera.target) - p);
        let frame = DMat3::from_quat(inv) * DMat3::from_cols(right, up, back);
        camera.set_frame_from(frame.x_axis, frame.z_axis);
        camera.target = target.into();
        camera.distance = (eye - target).length().max(1e-9);
        camera.snapped = false;
    }
    let (right, up) = camera.basis();
    let back = camera.to_eye();
    // Slides: the model moves with the cap, so the target the other way.
    let pan = PAN_RATE * 2.0 * camera.half_height() * s.speed * s.pan_speed * dt * sign;
    let t = DVec3::from(camera.target) - right * a[0] * pan - up * a[1] * pan;
    camera.target = t.into();
    // Pull towards you: the model comes closer (object mode); in camera
    // mode the eye flies back, target and all.
    if a[2] != 0.0 {
        match s.mode {
            Mode::Object => {
                let f = (-a[2] * ZOOM_RATE * s.speed * s.zoom_speed * dt).exp();
                camera.zoom(f, cursor, aspect);
            }
            Mode::Camera => {
                let step = a[2] * ZOOM_RATE * s.speed * s.zoom_speed * dt * camera.distance;
                camera.target = (DVec3::from(camera.target) + back * step).into();
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        Camera {
            target: [0.0; 3],
            distance: 10.0,
            ..Camera::default()
        }
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (DVec3::from(a) - DVec3::from(b)).length() < 1e-9
    }

    /// Invariant: in object mode the model follows the cap: a slide to
    /// the right moves the target left on screen (the model right), a pull
    /// towards you brings the eye closer, and camera mode does the
    /// opposite. Breaks if a sign of `apply` flips; the probe checks the
    /// device's axes, this checks what the camera does with them.
    #[test]
    fn object_mode_follows_the_cap_and_camera_mode_reverses() {
        let s = SpaceMouse::default();
        let mut c = cam();
        let (right, _) = c.basis();
        assert!(apply(
            &mut c,
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.05,
            &s,
            [0.0; 3],
            None,
            1.5
        ));
        assert!(DVec3::from(c.target).dot(right) < 0.0, "target went left");
        let mut c = cam();
        apply(
            &mut c,
            [0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            0.05,
            &s,
            [0.0; 3],
            None,
            1.5,
        );
        assert!(c.distance < 10.0, "pull brings the model closer");
        let camera_mode = SpaceMouse {
            mode: Mode::Camera,
            ..SpaceMouse::default()
        };
        let mut c = cam();
        apply(
            &mut c,
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.05,
            &camera_mode,
            [0.0; 3],
            None,
            1.5,
        );
        assert!(DVec3::from(c.target).dot(right) > 0.0, "eye went right");
        let mut c = cam();
        let eye0 = c.eye();
        apply(
            &mut c,
            [0.0, 0.0, -1.0, 0.0, 0.0, 0.0],
            0.05,
            &camera_mode,
            [0.0; 3],
            None,
            1.5,
        );
        assert!(
            (c.eye() - eye0).dot(cam().to_eye()) < 0.0,
            "push flies forward"
        );
        assert_eq!(c.distance, 10.0, "flying keeps the distance");
    }

    /// Invariant: a twist turns the model about the pivot, which stays
    /// where it is, and about the screen's up axis, so the eye keeps its
    /// distance from the pivot. Twisting anticlockwise (+ry) turns the
    /// model anticlockwise seen from above, so the eye goes round the
    /// other way, against the old screen right. Breaks if the pivot is
    /// not held or the turn's sign flips.
    #[test]
    fn a_twist_turns_about_the_pivot() {
        let s = SpaceMouse::default();
        let mut c = cam();
        let pivot = [1.0, 2.0, 0.5];
        let d0 = (c.eye() - DVec3::from(pivot)).length();
        let (right0, _) = c.basis();
        let eye0 = c.eye();
        for _ in 0..10 {
            apply(
                &mut c,
                [0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                0.01,
                &s,
                pivot,
                None,
                1.5,
            );
        }
        let d1 = (c.eye() - DVec3::from(pivot)).length();
        assert!((d0 - d1).abs() < 1e-6, "{d0} {d1}");
        // The scene turned anticlockwise about up, so the camera went
        // clockwise: the eye moved against the old screen right.
        assert!((c.eye() - eye0).dot(right0) < 0.0);
        // A turn about the target keeps the target.
        let mut c = cam();
        apply(
            &mut c,
            [0.0, 0.0, 0.0, 0.5, 0.5, 0.5],
            0.05,
            &s,
            [0.0; 3],
            None,
            1.5,
        );
        assert!(close(c.target, [0.0; 3]));
        assert!((c.distance - 10.0).abs() < 1e-9);
    }

    /// Invariant: rest is rest: inside the dead zone nothing moves, a
    /// switched-off axis does nothing, reversing flips the sign, the
    /// dominant rule keeps only the strongest axis, and an axis's speed
    /// scales that axis only (out of range refused). Breaks if the dead
    /// zone or a switch stops applying; a puck at rest would then drift.
    #[test]
    fn shaping_dead_zone_switches_and_dominant() {
        let mut s = SpaceMouse::default();
        assert_eq!(s.shape([0.04, -0.03, 0.0, 0.0, 0.0, 0.0]), [0.0; 6]);
        let mut c = cam();
        assert!(!apply(
            &mut c,
            [0.04, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.05,
            &s,
            [0.0; 3],
            None,
            1.5
        ));
        assert_eq!(s.shape([1.0, 0.0, 0.0, 0.0, 0.0, 0.0])[0], 1.0);
        s.tx.invert = true;
        assert_eq!(s.shape([1.0, 0.0, 0.0, 0.0, 0.0, 0.0])[0], -1.0);
        s.ty.enabled = false;
        assert_eq!(s.shape([0.0, 1.0, 0.0, 0.0, 0.0, 0.0])[1], 0.0);
        s.dominant = true;
        let a = s.shape([0.5, 0.0, 0.9, 0.3, 0.0, 0.0]);
        assert_eq!(a[0], 0.0);
        assert!(a[2] > 0.0);
        assert_eq!(a[3], 0.0);
        // Each axis's own speed scales it alone.
        let mut slow = SpaceMouse::default();
        slow.rx.speed = 0.5;
        let b = slow.shape([1.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
        assert_eq!((b[0], b[3], b[4]), (1.0, 0.5, 1.0));
        slow.rz.speed = 20.0;
        assert!(slow.check().is_err());
        assert!(SpaceMouse::default().check().is_ok());
        assert!(
            SpaceMouse {
                speed: 20.0,
                ..SpaceMouse::default()
            }
            .check()
            .is_err()
        );
    }

    /// Invariant: the motion is per second: two half steps move as far
    /// as one whole step (to first order), so the frame rate does not
    /// change the speed. Breaks if `dt` stops scaling a rate.
    #[test]
    fn motion_scales_with_time() {
        let s = SpaceMouse::default();
        let mut a = cam();
        apply(
            &mut a,
            [0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.02,
            &s,
            [0.0; 3],
            None,
            1.5,
        );
        let mut b = cam();
        apply(
            &mut b,
            [0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.01,
            &s,
            [0.0; 3],
            None,
            1.5,
        );
        apply(
            &mut b,
            [0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
            0.01,
            &s,
            [0.0; 3],
            None,
            1.5,
        );
        assert!(close(a.target, b.target), "{:?} {:?}", a.target, b.target);
    }

    /// Invariant: a pull in object mode with a cursor zooms towards the
    /// cursor (the point of the target plane under it stays under it, as
    /// the wheel's Zoom to cursor), and without one towards the target;
    /// `pivot = "centre"` reads from settings.toml. Breaks if `apply` drops
    /// the cursor or the setting's name changes.
    #[test]
    fn a_pull_zooms_towards_the_cursor() {
        let s = SpaceMouse::default();
        let (aspect, at) = (1.5, [0.5, 0.0]);
        let mut c = cam();
        let (right, _) = c.basis();
        let under = |c: &Camera| DVec3::from(c.target) + right * at[0] * c.half_height() * aspect;
        let before = under(&c);
        let pull = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        assert!(apply(&mut c, pull, 0.05, &s, [0.0; 3], Some(at), aspect));
        assert!(c.distance < 10.0, "came closer");
        assert!(
            (under(&c) - before).length() < 1e-9,
            "point stays under the cursor"
        );
        assert!(
            DVec3::from(c.target).dot(right) > 0.0,
            "target went towards it"
        );
        let mut c = cam();
        apply(&mut c, pull, 0.05, &s, [0.0; 3], None, aspect);
        assert!(close(c.target, [0.0; 3]));
        let t: SpaceMouse = toml::from_str("pivot = \"centre\"").unwrap();
        assert_eq!(t.pivot, Pivot::Centre);
        assert_eq!(SpaceMouse::default().pivot, Pivot::Cursor);
    }
}
