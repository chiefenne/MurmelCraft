//! The spherical cow in a vacuum, the model behind every estimate: a ball
//! of cells that can be simplified further, and the air let in. The air
//! flows as the exact potential flow about a sphere.

use egui::{Color32, Key, Rect, Role, Sense, Shape, Stroke, Ui, WidgetInfo};
use glam::{DAffine3, DVec3};
use murmel_engine::Camera;
use murmel_engine::theme::BurrowTokens;

use super::scene::{Scene, mix};
use crate::i18n::I18n;
use crate::style::color;

/// A cow, and water, which it mostly is.
const MASS_KG: f64 = 700.0;
const DENSITY: f64 = 1000.0;
/// A strong Föhn gust (m/s) and its air (kg/m³).
const WIND: f64 = 30.0;
const AIR: f64 = 1.2;
/// The drag coefficient of a smooth sphere at a Reynolds number of about
/// two million, past the drag crisis (Achenbach, J. Fluid Mech. 54, 1972).
const DRAG: f64 = 0.2;
/// The simplest cow is number 3, a point.
pub const POINT: usize = 3;
/// How long it moos (s).
const MOO_S: f64 = 2.2;

pub struct Cow {
    /// How often it was simplified.
    pub simple: usize,
    pub air: bool,
    moo: Option<f64>,
    yaw: f64,
    pitch: f64,
}

/// The cow's radius (m) from its mass.
pub fn radius_m() -> f64 {
    (3.0 * MASS_KG / (4.0 * std::f64::consts::PI * DENSITY)).cbrt()
}

/// The drag of the round cow in the Föhn (N).
pub fn drag_n() -> f64 {
    0.5 * AIR * WIND * WIND * DRAG * std::f64::consts::PI * radius_m().powi(2)
}

/// How far from the axis the streamline runs at `x` that comes from far
/// away at `b`, about a sphere of radius 1: the Stokes stream function
/// ½ρ²(1 − 1/r³) stays what it was.
fn streamline(b: f64, x: f64) -> f64 {
    let psi = |rho: f64| rho * rho * (1.0 - (rho * rho + x * x).powf(-1.5)) - b * b;
    let (mut low, mut high) = ((1.0 - x * x).max(0.0).sqrt().max(b), b + 1.5);
    for _ in 0..40 {
        let mid = 0.5 * (low + high);
        if psi(mid) < 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    0.5 * (low + high)
}

/// The speed there over the speed far away.
fn speed(x: f64, rho: f64) -> f64 {
    let r = x.hypot(rho).max(1.0);
    let (cos, sin) = (x / r, rho / r);
    let k = r.powi(-3);
    (cos * (1.0 - k)).hypot(sin * (1.0 + 0.5 * k))
}

/// Black or white hide.
fn patch(d: DVec3) -> bool {
    [
        ([0.75, -0.35, 0.55], 0.84),
        ([-0.6, 0.35, 0.72], 0.80),
        ([0.85, 0.5, -0.1], 0.86),
        ([-0.9, -0.35, -0.05], 0.85),
        ([0.1, 0.95, 0.2], 0.88),
        ([-0.2, -0.75, -0.62], 0.92),
    ]
    .iter()
    .any(|&(m, near)| {
        let wobble = 0.03 * (9.0 * d.x + 7.0 * d.z).sin();
        d.dot(DVec3::from(m).normalize()) > near + wobble
    })
}

impl Cow {
    pub fn new() -> Self {
        Self {
            simple: 0,
            air: false,
            moo: None,
            yaw: -52.0,
            pitch: 14.0,
        }
    }

    pub fn keys(&mut self, pressed: &[Key], now: f64) {
        for k in pressed {
            match k {
                Key::ArrowLeft => self.yaw += 10.0,
                Key::ArrowRight => self.yaw -= 10.0,
                Key::ArrowUp => self.pitch = (self.pitch + 5.0).min(80.0),
                Key::ArrowDown => self.pitch = (self.pitch - 5.0).max(-60.0),
                Key::Space | Key::Enter => self.moo = Some(now),
                _ => {}
            }
        }
    }

    pub fn words(&self, i18n: &I18n, now: f64) -> String {
        if self.moo.is_some_and(|m| now - m < MOO_S) {
            return i18n.tr(if self.air {
                "burrow-cow-moo-air"
            } else {
                "burrow-cow-moo-vacuum"
            });
        }
        i18n.tr(match self.simple {
            0 => "burrow-cow-whole",
            1 => "burrow-cow-no-legs",
            2 => "burrow-cow-round",
            _ => "burrow-cow-point",
        })
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &BurrowTokens,
        i18n: &I18n,
    ) -> egui::Response {
        let now = ui.input(|i| i.time);
        let resp = ui.interact(
            rect,
            ui.scope_id().with("burrow-cow"),
            Sense::click_and_drag(),
        );
        if resp.clicked() {
            self.moo = Some(now);
        }
        let d = resp.drag_delta();
        self.yaw -= f64::from(d.x) * 0.4;
        self.pitch = (self.pitch + f64::from(d.y) * 0.4).clamp(-60.0, 80.0);
        let cam = Camera {
            distance: 9.4,
            yaw_deg: self.yaw,
            pitch_deg: self.pitch,
            ..Camera::default()
        };
        let mut s = Scene::new(rect, cam, 8.0);
        // it drifts, as things in a vacuum do
        let float = DAffine3::from_translation(DVec3::Z * 0.07 * (0.9 * now).sin())
            * DAffine3::from_rotation_y(0.05 * (0.6 * now).sin())
            * DAffine3::from_rotation_z(if self.air { 0.0 } else { 0.12 * now });
        if self.air {
            wind(&mut s, t, now, self.simple == POINT);
        }
        if self.simple == POINT {
            if let Some(at) = s.at(DVec3::ZERO) {
                s.mark(
                    DVec3::ZERO,
                    Shape::circle_filled(at, 5.0, color(t.cow_dark)),
                );
                s.mark(
                    DVec3::ZERO,
                    Shape::circle_stroke(at, 5.0, Stroke::new(1.5, color(t.cow))),
                );
            }
        } else {
            self.body(&mut s, float, t, now);
        }
        let painter = ui.painter_at(rect);
        s.paint(&painter);
        let about = format!("{}. {}", i18n.tr("burrow-cow-title"), self.words(i18n, now));
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, about.clone()));
        resp
    }

    fn body(&self, s: &mut Scene, tf: DAffine3, t: &BurrowTokens, now: f64) {
        let (white, black) = (color(t.cow), color(t.cow_dark));
        let (pink, horn) = (color(t.cow_pink), color(t.tooth));
        let edge = mix(white, black, 0.62);
        const ROUND: usize = 36;
        const HIGH: usize = 18;
        let p = |i: usize, k: usize| {
            let a = i as f64 / ROUND as f64 * std::f64::consts::TAU;
            let b = (k as f64 / HIGH as f64 - 0.5) * std::f64::consts::PI;
            // the poles lie under the head and the tail
            DVec3::new(b.cos() * a.cos(), b.sin(), -b.cos() * a.sin())
        };
        for i in 0..ROUND {
            for k in 0..HIGH {
                let quad = [p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)];
                let mid = quad.iter().sum::<DVec3>().normalize();
                let c = if patch(mid) { black } else { white };
                let pts: Vec<_> = match k {
                    0 => vec![quad[0], quad[2], quad[3]],
                    k if k + 1 == HIGH => vec![quad[0], quad[1], quad[2]],
                    _ => quad.to_vec(),
                };
                let pts: Vec<_> = pts.iter().map(|&q| tf.transform_point3(q)).collect();
                s.face(&pts, c, Some(edge));
            }
        }
        if self.simple >= 2 {
            return;
        }
        // the head on the front (-y), the tail behind
        let head = tf * DAffine3::from_translation(DVec3::new(0.0, -1.12, 0.42));
        let mooing = self.moo.is_some_and(|m| now - m < 1.2);
        s.ball(head, [0.0, 0.0, 0.0], [0.27, 0.30, 0.29], white, 9);
        s.ball(head, [0.0, -0.24, -0.11], [0.22, 0.17, 0.15], pink, 8);
        if mooing {
            s.ball(head, [0.0, -0.36, -0.19], [0.10, 0.07, 0.07], black, 6);
        }
        for x in [-1.0, 1.0] {
            s.ball(
                head,
                [0.08 * x, -0.40, -0.07],
                [0.028, 0.02, 0.024],
                black,
                5,
            );
            s.ball(head, [0.13 * x, -0.25, 0.09], [0.04, 0.035, 0.05], black, 6);
            s.ball(head, [0.36 * x, 0.03, 0.08], [0.15, 0.05, 0.08], black, 6);
            s.bar(
                head,
                [0.15 * x, 0.0, 0.22],
                [0.27 * x, -0.05, 0.47],
                0.055,
                0.012,
                horn,
            );
        }
        let swing = 0.35 * (2.1 * now).sin();
        let end = [swing, 1.42, 0.05];
        s.bar(tf, [0.0, 0.97, 0.3], end, 0.035, 0.028, white);
        s.ball(tf, end, [0.07, 0.07, 0.13], black, 6);
        if self.simple >= 1 {
            return;
        }
        for (x, y) in [(-0.42, -0.45), (0.42, -0.45), (-0.42, 0.45), (0.42, 0.45)] {
            s.bar(tf, [x, y, -1.18], [x, y, -0.7], 0.105, 0.13, white);
            s.bar(tf, [x, y, -1.32], [x, y, -1.18], 0.12, 0.105, black);
        }
        s.ball(tf, [0.0, 0.28, -0.98], [0.24, 0.26, 0.16], pink, 8);
        for (x, y) in [(-0.1, 0.2), (0.1, 0.2), (-0.1, 0.38), (0.1, 0.38)] {
            s.bar(tf, [x, y, -1.2], [x, y, -1.08], 0.022, 0.035, pink);
        }
    }
}

/// Streamlines along +x, coloured by speed, a brighter pulse running on
/// each. About a point there is nothing to go round.
fn wind(s: &mut Scene, t: &BurrowTokens, now: f64, point: bool) {
    let (slow, fast) = (color(t.water), color(t.hit));
    const STEPS: usize = 64;
    for (ring, count) in [(0.12, 6), (0.45, 10), (0.85, 14), (1.3, 18)] {
        for k in 0..count {
            let a = (k as f64 + 0.5 * ring) / count as f64 * std::f64::consts::TAU;
            let at = |i: usize| {
                let x = i as f64 / STEPS as f64 * 7.0 - 3.5;
                let rho = if point {
                    ring
                } else {
                    1.01 * streamline(ring, x)
                };
                (DVec3::new(x, rho * a.cos(), rho * a.sin()), x, rho)
            };
            for i in 0..STEPS {
                let ((p, x, rho), (q, ..)) = (at(i), at(i + 1));
                let v = if point { 1.0 } else { speed(x, rho) };
                let c = mix(slow, fast, ((v - 0.6) / 0.9).clamp(0.0, 1.0) as f32);
                let run = (x / 3.5 - 0.9 * now + 0.37 * k as f64).rem_euclid(1.0) as f32;
                let c: Color32 = c.gamma_multiply(0.35 + 0.65 * run);
                if let (Some(from), Some(to)) = (s.at(p), s.at(q)) {
                    s.mark(
                        0.5 * (p + q),
                        Shape::line_segment([from, to], Stroke::new(1.6, c)),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the air goes round the cow: every streamline stays
    /// outside the sphere, is back at its own distance far away, and is
    /// half as fast again beside the sphere (the known 1.5). Breaks if the
    /// stream function or its root were wrong.
    #[test]
    fn the_air_goes_round() {
        for b in [0.05, 0.4, 1.0, 1.6] {
            for i in 0..=60 {
                let x = f64::from(i) * 0.1 - 3.0;
                assert!(streamline(b, x).hypot(x) >= 1.0 - 1e-9, "{b} {x}");
            }
            assert!((streamline(b, 40.0) - b).abs() < 1e-3);
        }
        assert!((speed(0.0, 1.0) - 1.5).abs() < 1e-12);
        assert!(speed(1.0, 0.0).abs() < 1e-12, "it stands still at the nose");
    }

    /// Invariant: 700 kg of water are a ball of 1.1 m, and the Föhn pushes
    /// it with about 100 N. Breaks if a unit slipped.
    #[test]
    fn the_numbers_are_right() {
        assert!((radius_m() - 0.551).abs() < 1e-3);
        assert!((drag_n() - 103.0).abs() < 1.0, "{}", drag_n());
    }
}
