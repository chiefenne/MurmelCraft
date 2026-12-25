//! The rubber duck: it sits beside the model and listens to a problem
//! until the one who tells it has found the answer. What is told stays in
//! this window's memory and is gone with the duck: nothing is stored,
//! nothing is sent, nothing answers but a list of good questions.

use egui::{RichText, Sense, Vec2};
use glam::{DAffine3, DVec3};
use murmel_engine::theme::BurrowTokens;
use murmel_engine::{Camera, Projection};

use super::scene::Scene;
use crate::app::MurmelApp;
use crate::style::color;

/// What a word in the story makes the duck ask.
const EARS: [(&[&str], &str); 6] = [
    (
        &["diverg", "blew", "blow", "nan", "crash", "explod"],
        "burrow-duck-diverge",
    ),
    (&["residual"], "burrow-duck-residual"),
    (
        &["inlet", "outlet", "boundary", "wall", "patch"],
        "burrow-duck-boundary",
    ),
    (&["mesh", "cell", "layer"], "burrow-duck-mesh"),
    (&["slow", "hours", "long time"], "burrow-duck-slow"),
    (&["millimet", "inch", "unit", "scale"], "burrow-duck-units"),
];

/// What it asks when no word caught its ear.
const ASKS: [&str; 7] = [
    "burrow-duck-ask-1",
    "burrow-duck-ask-2",
    "burrow-duck-ask-3",
    "burrow-duck-ask-4",
    "burrow-duck-ask-5",
    "burrow-duck-ask-6",
    "burrow-duck-ask-7",
];

#[derive(Default)]
pub struct Duck {
    pub story: String,
    /// The questions asked so far.
    asked: Vec<&'static str>,
    turns: usize,
    /// When it last nodded.
    nod: f64,
    pub found: bool,
}

impl Duck {
    /// It heard the story: a question it has not asked yet, the plain ones
    /// again from the first when all were asked.
    pub fn listen(&mut self, now: f64) {
        let story = std::mem::take(&mut self.story).to_lowercase();
        let caught = EARS
            .iter()
            .find(|(words, q)| !self.asked.contains(q) && words.iter().any(|w| story.contains(w)))
            .map(|&(_, q)| q);
        let q = caught.unwrap_or_else(|| {
            let q = ASKS[self.turns % ASKS.len()];
            self.turns += 1;
            q
        });
        self.asked.push(q);
        self.nod = now;
    }

    pub fn says(&self) -> &'static str {
        if self.found {
            "burrow-duck-found"
        } else {
            self.asked.last().copied().unwrap_or("burrow-duck-hello")
        }
    }
}

fn draw(s: &mut Scene, tf: DAffine3, look: f64, t: &BurrowTokens) {
    let (duck, beak, eye) = (color(t.duck), color(t.flame), color(t.nose));
    s.ball(tf, [0.0, 0.08, 0.30], [0.36, 0.46, 0.30], duck, 11);
    s.ball(tf, [0.0, 0.50, 0.46], [0.13, 0.17, 0.10], duck, 6);
    for x in [-1.0, 1.0] {
        s.ball(tf, [0.33 * x, 0.12, 0.34], [0.08, 0.27, 0.16], duck, 7);
    }
    let head = tf
        * DAffine3::from_translation(DVec3::new(0.0, -0.20, 0.76))
        * DAffine3::from_rotation_z(look);
    s.ball(head, [0.0, 0.0, 0.0], [0.25, 0.26, 0.24], duck, 10);
    s.ball(head, [0.0, -0.29, -0.05], [0.13, 0.14, 0.035], beak, 7);
    s.ball(head, [0.0, -0.27, 0.0], [0.10, 0.11, 0.035], beak, 7);
    for x in [-1.0, 1.0] {
        s.ball(head, [0.12 * x, -0.20, 0.08], [0.035, 0.03, 0.045], eye, 6);
    }
}

impl MurmelApp {
    pub(crate) fn duck_window(&mut self, ctx: &egui::Context) {
        let Some(mut duck) = self.burrow.duck.take() else {
            return;
        };
        let p = self.palette(ctx).clone();
        let now = self.now;
        let mut open = true;
        let mut leave = false;
        egui::Window::new(self.i18n.tr("burrow-duck-title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(300.0)
            .default_pos(self.viewport_rect.right_bottom() - Vec2::new(340.0, 440.0))
            .show(ctx, |ui| {
                ui.set_width(300.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 150.0), Sense::hover());
                let tokens = &self.session.tokens.burrow;
                let cam = Camera {
                    target: [0.0, 0.0, 0.48],
                    distance: 0.68 / (0.5 * 30.0f64.to_radians()).tan(),
                    yaw_deg: -62.0,
                    pitch_deg: 12.0,
                    projection: Projection::Orthographic,
                    ..Camera::default()
                };
                let mut s = Scene::new(rect, cam, 3.0);
                let nod = (1.0 - (now - duck.nod) / 0.9).max(0.0);
                let nod = if duck.asked.is_empty() { 0.0 } else { nod };
                let joy = if duck.found {
                    (6.0 * now).sin().abs()
                } else {
                    0.0
                };
                // on the water: a slow bob, a nod when it has listened
                let tf =
                    DAffine3::from_translation(DVec3::Z * (0.02 * (1.7 * now).sin() + 0.12 * joy))
                        * DAffine3::from_rotation_y(0.04 * (1.1 * now).sin())
                        * DAffine3::from_rotation_x(0.22 * nod * (14.0 * nod).sin());
                draw(&mut s, tf, 0.35 * (0.5 * now).sin(), tokens);
                let water = |k: usize, r: f64| {
                    let a = k as f64 / 40.0 * std::f64::consts::TAU;
                    let wave = 0.012 * (3.0 * now + 5.0 * a).sin();
                    DVec3::new(r * a.cos(), 0.08 + 1.25 * r * a.sin(), 0.14 + wave)
                };
                s.layer = 1;
                for k in 0..40 {
                    // only the near half lies before the duck
                    let near = water(k, 1.0) - DVec3::new(0.0, 0.08, 0.14);
                    s.layer = u8::from(near.dot(s_eye(-62.0)) > 0.0);
                    let quad = [
                        water(k, 0.36),
                        water(k, 0.62),
                        water(k + 1, 0.62),
                        water(k + 1, 0.36),
                    ];
                    s.face(&quad, color(tokens.water), None);
                }
                s.paint(&ui.painter_at(rect));
                ui.label(self.i18n.tr(duck.says()));
                ui.add_space(4.0);
                if duck.found {
                    leave = ui.button(self.i18n.tr("burrow-duck-thanks")).clicked();
                    return;
                }
                let name = ui.label(
                    RichText::new(self.i18n.tr("burrow-duck-tell"))
                        .small()
                        .color(color(p.text_secondary)),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut duck.story)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(name.id);
                ui.horizontal(|ui| {
                    let told = !duck.story.trim().is_empty();
                    let go = egui::Button::new(self.i18n.tr("burrow-duck-go-on"));
                    if ui.add_enabled(told, go).clicked() {
                        duck.listen(now);
                    }
                    if ui.button(self.i18n.tr("burrow-duck-got-it")).clicked() {
                        duck.found = true;
                    }
                });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        if open && !leave {
            self.burrow.duck = Some(duck);
        }
    }
}

/// The level direction towards an eye at `yaw` degrees.
fn s_eye(yaw: f64) -> DVec3 {
    let a = yaw.to_radians();
    DVec3::new(a.cos(), a.sin(), 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the duck asks about what it was told, asks no such
    /// question twice, and always has a question left. Breaks if a caught
    /// word asked the same thing for ever.
    #[test]
    fn it_listens() {
        let mut d = Duck::default();
        assert_eq!(d.says(), "burrow-duck-hello");
        let mut tell = |s: &str| {
            d.story = s.into();
            d.listen(1.0);
            assert!(d.story.is_empty());
            d.says()
        };
        assert_eq!(tell("My run DIVERGED at the outlet"), "burrow-duck-diverge");
        assert_eq!(tell("It diverged at the outlet"), "burrow-duck-boundary");
        assert_eq!(tell("it diverged at the outlet"), "burrow-duck-ask-1");
        for _ in 0..20 {
            assert!(ASKS.contains(&tell("hm")));
        }
    }
}
