//! The Bergisel ski jump in the window: the marmot on its skis, the hill
//! with its marks, the tower, the woods and the Nordkette behind, and the
//! bar that shows the one key's work.

use egui::{Align2, Color32, FontId, Key, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, WidgetInfo};
use glam::{DAffine3, DVec3};
use murmel_engine::Camera;
use murmel_engine::theme::{BurrowTokens, Palette};

use super::jump::{self, BEST_LEAN, GOOD_LEAN, HS_M, Jump, K_M, Landing, Phase, RECORD_M};
use super::marmot::{self, Arms};
use super::scene::{Scene, mix};
use crate::i18n::I18n;
use crate::style::color;

/// How tall the marmot is drawn (m): larger than life, to be seen.
const TALL: f64 = 3.6;
/// Half the width of the landing slope (m).
const WIDE: f64 = 9.0;

pub struct Hill {
    pub jump: Jump,
    /// The best length so far (m).
    pub best: f64,
    last: Option<f64>,
    landed_at: f64,
    /// Space is held (the key events are the burrow's own).
    held: bool,
}

/// A number between 0 and 1 that belongs to `k`, for trees and crowd.
fn scatter(k: i64) -> f64 {
    ((k as f64 * 12.9898).sin() * 43758.5453).rem_euclid(1.0)
}

impl Hill {
    pub fn new(luck: u64, best: f64) -> Self {
        Self {
            jump: Jump::new(luck),
            best,
            last: None,
            landed_at: 0.0,
            held: false,
        }
    }

    pub fn again(&mut self, luck: u64) {
        self.jump = Jump::new(luck);
        self.last = None;
    }

    /// The next frame takes no time (the pictures stop a flight).
    #[cfg(test)]
    pub fn pause(&mut self) {
        self.last = None;
    }

    /// The jump is over and can be read.
    pub fn told(&self, now: f64) -> bool {
        self.jump.phase == Phase::Down && now - self.landed_at > 1.5
    }

    pub fn keys(&mut self, pressed: &[Key], now: f64) {
        if pressed.contains(&Key::Space) || pressed.contains(&Key::Enter) {
            if self.told(now) {
                self.again(now.to_bits());
            }
            self.held = true;
        }
    }

    pub fn words(&self, i18n: &I18n) -> String {
        let j = &self.jump;
        match (j.phase, j.result) {
            (Phase::Gate, _) => i18n.tr("burrow-jump-gate"),
            (Phase::InRun, _) => i18n.tr("burrow-jump-inrun"),
            (Phase::Flight, _) if j.tumbling => i18n.tr("burrow-jump-tumble"),
            (Phase::Flight, _) => match j.leap {
                None => i18n.tr("burrow-jump-no-leap"),
                Some(q) if q > 0.8 => i18n.tr("burrow-jump-good-leap"),
                Some(_) => i18n.tr("burrow-jump-weak-leap"),
            },
            (Phase::Down, Some(r)) => {
                let key = match r.landing {
                    Landing::Fall => "burrow-jump-fall",
                    _ if r.length > RECORD_M => "burrow-jump-record",
                    _ if r.length >= K_M => "burrow-jump-beyond-k",
                    Landing::Telemark => "burrow-jump-telemark",
                    Landing::Parallel => "burrow-jump-parallel",
                };
                i18n.tr_args(
                    key,
                    &[
                        ("length", format!("{:.1}", r.length).into()),
                        ("points", format!("{:.1}", r.points).into()),
                    ],
                )
            }
            (Phase::Down, None) => String::new(),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &BurrowTokens,
        p: &Palette,
        i18n: &I18n,
    ) -> egui::Response {
        let now = ui.input(|i| i.time);
        let resp = ui.interact(
            rect,
            ui.scope_id().with("burrow-jump"),
            Sense::click_and_drag(),
        );
        // the key or the mouse button, whichever is down
        let mouse = resp.is_pointer_button_down_on();
        let key = ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter));
        self.held &= key;
        if resp.clicked() && self.told(now) {
            self.again(now.to_bits());
        } else {
            let dt = self.last.map_or(0.0, |l| now - l);
            self.jump.run(dt, self.held || mouse);
        }
        self.last = Some(now);
        if self.jump.phase != Phase::Down {
            self.landed_at = now;
        } else if let Some(r) = self.jump.result
            && r.landing != Landing::Fall
        {
            self.best = self.best.max(r.length);
        }

        let j = &self.jump;
        let at = DVec3::new(j.x, 0.0, j.z);
        // the camera flies along beside the marmot, a little ahead
        let high = if j.phase == Phase::Flight {
            j.height().clamp(0.0, 12.0)
        } else {
            0.0
        };
        let cam = Camera {
            target: (at + DVec3::new(6.0, 0.0, 0.4 - 0.45 * high)).into(),
            distance: 52.0 + 2.2 * high,
            yaw_deg: -68.0,
            pitch_deg: 9.0,
            ..Camera::default()
        };
        let painter = ui.painter_at(rect);
        nordkette(&painter, rect, j.x, t);
        let mut s = Scene::new(rect, cam, 400.0);
        self.ground(&mut s, t, now, i18n);
        self.jumper(&mut s, t, now);
        s.paint(&painter);
        self.bar(&painter, rect, t, p, i18n);
        if let Some(r) = j.result {
            let text = i18n.tr_args(
                "burrow-jump-length",
                &[("length", format!("{:.1}", r.length).into())],
            );
            painter.text(
                rect.center_top() + egui::vec2(0.0, 60.0),
                Align2::CENTER_CENTER,
                text,
                FontId::new(40.0, egui::FontFamily::Name(crate::style::SEMIBOLD.into())),
                color(t.ink),
            );
        }
        let about = format!("{}. {}", i18n.tr("burrow-jump-title"), self.words(i18n));
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, about.clone()));
        resp
    }

    fn ground(&self, s: &mut Scene, t: &BurrowTokens, now: f64, i18n: &I18n) {
        let j = &self.jump;
        let snow = color(t.snow);
        let shade = color(t.snow_shade);
        let line = Some(mix(snow, color(t.snow_shadow), 0.35));
        let (from, to) = (j.x - 70.0, j.x + 110.0);
        let line_of = jump::inrun();
        // the in-run's height at x < 0
        let up = |x: f64| {
            let k = line_of.partition_point(|p| p.0 > x).min(line_of.len() - 1);
            let last = line_of[line_of.len() - 1];
            if x < last.0 { last.1 } else { line_of[k].1 }
        };
        let z = |x: f64| {
            if x < 0.0 {
                up(x) - jump::TABLE_HIGH_M
            } else {
                j.hill.z(x)
            }
        };
        s.glow = 0.86;
        let first = (from / 5.0).floor() as i64;
        for k in first..(to / 5.0).ceil() as i64 {
            let (a, b) = (k as f64 * 5.0, (k + 1) as f64 * 5.0);
            // the slope in cells, the woods' ground beside it
            s.layer = 0;
            s.face(
                &[
                    DVec3::new(a, WIDE, z(a)),
                    DVec3::new(b, WIDE, z(b)),
                    DVec3::new(b, 60.0, z(b) + 9.0),
                    DVec3::new(a, 60.0, z(a) + 9.0),
                ],
                shade,
                None,
            );
            s.face(
                &[
                    DVec3::new(a, -40.0, z(a) - 5.0),
                    DVec3::new(b, -40.0, z(b) - 5.0),
                    DVec3::new(b, -WIDE, z(b)),
                    DVec3::new(a, -WIDE, z(a)),
                ],
                shade,
                None,
            );
            s.layer = 1;
            for row in 0..4 {
                let y = -WIDE + f64::from(row) * WIDE * 0.5;
                let h = WIDE * 0.5;
                s.face(
                    &[
                        DVec3::new(a, y, z(a)),
                        DVec3::new(b, y, z(b)),
                        DVec3::new(b, y + h, z(b)),
                        DVec3::new(a, y + h, z(a)),
                    ],
                    snow,
                    line,
                );
            }
            for n in 0..3 {
                self.tree(s, t, k * 3 + n, a + 1.7 * n as f64, &z);
            }
        }
        s.glow = 0.62;
        // the lengths, every five metres; K red, HS blue as on the hill
        s.layer = 2;
        for k in 14..30 {
            let m = f64::from(k) * 5.0;
            let x = j.hill.mark(m);
            if x < from || x > to {
                continue;
            }
            let near = DVec3::new(x, -WIDE - 1.3, j.hill.z(x) + 0.8);
            s.text(near, format!("{m:.0}"), 14.0, color(t.ink));
        }
        for (m, c, name) in [(K_M, color(t.hit), "K"), (HS_M, color(t.water), "HS")] {
            let x = j.hill.mark(m);
            let quad = [(0.0, -WIDE), (0.7, -WIDE), (0.7, WIDE), (0.0, WIDE)]
                .map(|(d, y)| DVec3::new(x + d, y, j.hill.z(x + d) + 0.03));
            s.face(&quad, c, None);
            let far = DVec3::new(x, WIDE + 1.6, j.hill.z(x) + 1.2);
            s.text(far, name.into(), 15.0, c);
        }
        // the flag of the hill record
        let x = j.hill.mark(RECORD_M);
        let foot = DVec3::new(x, WIDE + 1.0, j.hill.z(x));
        s.bar(
            DAffine3::from_translation(foot),
            [0.0; 3],
            [0.0, 0.0, 4.0],
            0.07,
            0.07,
            color(t.hull),
        );
        let flag = [(0.0, 2.7), (2.6, 2.7), (2.6, 4.0), (0.0, 4.0)]
            .map(|(dx, dz)| foot + DVec3::new(dx, 0.0, dz));
        s.face(&flag, color(t.hit), None);
        s.text(
            foot + DVec3::Z * 5.2,
            i18n.tr("burrow-jump-hill-record"),
            13.0,
            color(t.ink),
        );
        self.crowd(s, t, now);

        // the in-run, a beam with its track, and the tower at its top
        if from < 0.0 {
            s.layer = 3;
            let beam = color(t.concrete);
            for w in line_of.windows(2).step_by(1) {
                let (b, a) = (w[0], w[1]);
                let ring = |dz: f64| {
                    [
                        DVec3::new(a.0, -1.7, a.1 + dz),
                        DVec3::new(b.0, -1.7, b.1 + dz),
                        DVec3::new(b.0, 1.7, b.1 + dz),
                        DVec3::new(a.0, 1.7, a.1 + dz),
                    ]
                };
                let deep = jump::TABLE_HIGH_M;
                let (low, top) = (ring(-deep), ring(-0.05));
                s.face(&[low[0], low[1], top[1], top[0]], beam, None);
                s.face(&top, snow, None);
            }
            // the edge of the table, where the leap belongs
            s.layer = 4;
            s.face(
                &[
                    DVec3::new(-0.9, -1.7, 0.18),
                    DVec3::new(0.0, -1.7, 0.0),
                    DVec3::new(0.0, 1.7, 0.0),
                    DVec3::new(-0.9, 1.7, 0.18),
                ],
                color(t.hit),
                None,
            );
            self.tower(s, t, line_of[line_of.len() - 1]);
        }
    }

    fn tree(&self, s: &mut Scene, t: &BurrowTokens, k: i64, x: f64, z: &dyn Fn(f64) -> f64) {
        let y = WIDE + 6.0 + 34.0 * scatter(k);
        // the people stand here
        if (164.0..234.0).contains(&x) && y < WIDE + 19.0 {
            return;
        }
        let tall = 5.0 + 5.0 * scatter(k + 7);
        let foot = DVec3::new(x, y, z(x) + 9.0 * (y - WIDE) / (60.0 - WIDE));
        let tf = DAffine3::from_translation(foot);
        let green = mix(color(t.fir), color(t.snow), 0.18 * scatter(k + 3) as f32);
        s.layer = 1;
        for n in 0..3 {
            let n = f64::from(n);
            let (low, high) = (0.12 + 0.26 * n, 0.52 + 0.24 * n);
            s.bar(
                tf,
                [0.0, 0.0, tall * low],
                [0.0, 0.0, tall * high],
                tall * (0.24 - 0.055 * n),
                0.02,
                if n > 1.0 {
                    mix(green, color(t.snow), 0.5)
                } else {
                    green
                },
            );
        }
    }

    /// The people at the bottom; they jump when the marmot passes K.
    fn crowd(&self, s: &mut Scene, t: &BurrowTokens, now: f64) {
        let j = &self.jump;
        if j.x < 60.0 {
            return;
        }
        let glad = j
            .result
            .is_some_and(|r| r.length >= K_M && r.landing != Landing::Fall);
        let coats = [t.hit, t.water, t.flame, t.fir, t.fur, t.deck];
        s.layer = 2;
        for k in 0..260i64 {
            let x = 168.0 + 62.0 * scatter(k);
            let y = WIDE + 3.0 + 14.0 * scatter(k + 1000);
            let hop = if glad {
                0.9 * (8.0 * now + 6.0 * scatter(k + 5)).sin().abs()
            } else {
                0.0
            };
            let foot = DVec3::new(x, y, j.hill.z(x) + 0.35 * (y - WIDE) + hop);
            let tf = DAffine3::from_translation(foot);
            let coat = color(coats[k as usize % coats.len()]);
            s.bar(tf, [0.0; 3], [0.0, 0.0, 1.45], 0.42, 0.22, coat);
            if let Some(at) = s.at(foot + DVec3::Z * 1.65) {
                s.mark(foot, Shape::circle_filled(at, 2.6, color(t.fur_light)));
            }
        }
    }

    fn tower(&self, s: &mut Scene, t: &BurrowTokens, gate: (f64, f64)) {
        let beam = color(t.concrete);
        let tf = DAffine3::from_translation(DVec3::new(gate.0 - 6.0, 0.0, gate.1));
        s.block(tf, [-2.6, -2.6, -42.0], [2.6, 2.6, 8.0], beam, None);
        // the head with the café, its windows lit
        let ring = |r: f64, z: f64, long: f64| -> Vec<DVec3> {
            (0..14)
                .map(|k| {
                    let a = f64::from(k) / 14.0 * std::f64::consts::TAU;
                    tf.transform_point3(DVec3::new(long + r * 1.35 * a.cos(), r * a.sin(), z))
                })
                .collect()
        };
        let metal = color(t.hull);
        s.loft(&ring(3.0, 8.0, 0.0), &ring(5.2, 10.5, 0.6), metal, None);
        s.loft(
            &ring(5.2, 10.5, 0.6),
            &ring(5.6, 13.0, 0.8),
            color(t.flame),
            None,
        );
        s.loft(&ring(5.7, 13.0, 0.8), &ring(4.2, 15.5, 0.2), metal, None);
        // the bar the marmot sits on
        s.bar(
            DAffine3::from_translation(DVec3::new(gate.0, 0.0, gate.1)),
            [-0.6, -1.8, 0.8],
            [-0.6, 1.8, 0.8],
            0.12,
            0.12,
            metal,
        );
    }

    fn jumper(&self, s: &mut Scene, t: &BurrowTokens, now: f64) {
        let j = &self.jump;
        let fell = j.tumbling || j.result.is_some_and(|r| r.landing == Landing::Fall);
        // how far the skis point above the path, how far the body leans
        // over them, how far they open to a V
        let (rise, bend, open) = match j.phase {
            Phase::Gate => (0.0, 0.35, 0.0),
            Phase::InRun => (0.0, 0.95, 0.0),
            Phase::Flight => (0.72 * j.lean, 0.1 + 1.3 * j.lean, 0.22 * j.lean.min(0.7)),
            Phase::Down => (0.0, -0.4 * j.path() + 0.5 * j.lean, 0.0),
        };
        let pitch = j.path() - rise;
        let spin = if fell && j.speed() > 1.0 {
            7.0 * now
        } else {
            0.0
        };
        let bend = if fell && spin == 0.0 { 1.45 } else { bend };
        let base = DAffine3::from_translation(DVec3::new(j.x, 0.0, j.z + 0.12))
            * DAffine3::from_rotation_y(pitch)
            // the marmot looks along -y; ahead is +x here
            * DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2)
            * DAffine3::from_scale(DVec3::splat(TALL));
        let body = base
            * DAffine3::from_translation(DVec3::Z * if spin == 0.0 { 0.0 } else { 0.3 })
            * DAffine3::from_rotation_x(bend + spin)
            * DAffine3::from_translation(DVec3::Z * if spin == 0.0 { 0.0 } else { -0.3 });

        // the shadow on the slope tells how high it still is
        s.layer = 2;
        if j.phase == Phase::Flight {
            let ring: Vec<DVec3> = (0..16)
                .map(|k| {
                    let a = f64::from(k) / 16.0 * std::f64::consts::TAU;
                    let x = j.x + 1.9 * a.cos();
                    DVec3::new(x, 0.7 * a.sin(), j.hill.z(x) + 0.05)
                })
                .collect();
            s.face(&ring, color(t.snow_shadow), None);
        }
        s.layer = 5;
        for side in [-1.0, 1.0] {
            let ski = base
                * DAffine3::from_translation(DVec3::new(0.12 * side, 0.45, 0.0))
                * DAffine3::from_rotation_z(open * side);
            s.block(
                ski,
                [-0.045, -1.35, -0.035],
                [0.045, 0.0, 0.0],
                color(t.hit),
                None,
            );
            s.block(
                ski * DAffine3::from_translation(DVec3::new(0.0, -1.35, -0.035))
                    * DAffine3::from_rotation_x(-0.45),
                [-0.045, -0.16, 0.0],
                [0.045, 0.0, 0.03],
                color(t.hit),
                None,
            );
        }
        s.layer = 6;
        let arms = match j.result {
            Some(r) if r.length >= K_M && !fell => Arms::Up,
            _ => Arms::Rest,
        };
        marmot::draw(s, body, arms, 0.0, t);
    }

    /// The bar of the one key: before the edge how near it is, in the air
    /// how far the marmot leans.
    fn bar(&self, painter: &egui::Painter, rect: Rect, t: &BurrowTokens, p: &Palette, i18n: &I18n) {
        let j = &self.jump;
        let (value, good, left, right) = match j.phase {
            Phase::InRun => (
                1.0 - (j.to_edge_s() / 1.6).min(1.0),
                0.9..1.0,
                "burrow-jump-bar-far",
                "burrow-jump-bar-edge",
            ),
            Phase::Flight => (
                j.lean,
                BEST_LEAN - GOOD_LEAN..BEST_LEAN + GOOD_LEAN,
                "burrow-jump-bar-up",
                "burrow-jump-bar-flat",
            ),
            _ => return,
        };
        let size = egui::vec2(320.0f32.min(rect.width() - 160.0), 14.0);
        let b = Rect::from_center_size(rect.center_bottom() - egui::vec2(0.0, 48.0), size);
        let at = |v: f64| b.left() + b.width() * v as f32;
        painter.rect_filled(b.expand2(egui::vec2(70.0, 14.0)), 8.0, color(p.bg_panel));
        painter.rect_filled(b, 4.0, color(p.bg_raised));
        let zone = Rect::from_x_y_ranges(at(good.start)..=at(good.end), b.y_range());
        painter.rect_filled(zone, 2.0, color(p.status_ok));
        if j.phase == Phase::Flight {
            let over = Rect::from_x_y_ranges(at(0.93)..=b.right(), b.y_range());
            painter.rect_filled(over, 2.0, color(p.status_error));
            // up to here a landing holds
            let x = at(jump::STAND_LEAN);
            painter.line_segment(
                [Pos2::new(x, b.top()), Pos2::new(x, b.bottom())],
                Stroke::new(2.0, color(p.text_secondary)),
            );
        }
        let x = at(value);
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(x, b.top() + 3.0),
                Pos2::new(x - 7.0, b.top() - 9.0),
                Pos2::new(x + 7.0, b.top() - 9.0),
            ],
            color(t.flame),
            Stroke::new(1.0, color(t.ink)),
        ));
        for (key, x, align) in [
            (left, b.left() - 8.0, Align2::RIGHT_CENTER),
            (right, b.right() + 8.0, Align2::LEFT_CENTER),
        ] {
            painter.text(
                Pos2::new(x, b.center().y),
                align,
                i18n.tr(key),
                FontId::proportional(12.0),
                color(p.text_primary),
            );
        }
    }
}

/// The sky and the mountains north of the town, far enough away to move
/// only a little.
fn nordkette(painter: &egui::Painter, r: Rect, x: f64, t: &BurrowTokens) {
    super::backdrop(painter, r, color(t.sky), color(t.sky_low));
    let shift = x * 0.0009;
    for (base, high, c, seed) in [
        (0.50, 0.30, mix(color(t.sky_low), color(t.rock), 0.45), 0.0),
        (0.62, 0.20, mix(color(t.sky_low), color(t.rock), 0.75), 2.7),
    ] {
        let ridge = |u: f64| {
            let u = u + shift * (1.0 + seed) + seed;
            let teeth = |f: f64| 1.0 - 2.0 * ((u * f).fract().abs() - 0.5).abs();
            0.5 * (2.1 * u).sin().abs() + 0.28 * teeth(3.7) + 0.14 * teeth(9.1) + 0.08 * teeth(23.0)
        };
        let n = 160;
        let (mut rock, mut cap) = (egui::Mesh::default(), egui::Mesh::default());
        let snow: Color32 = mix(c, color(t.snow), 0.75);
        for k in 0..=n {
            let u = f64::from(k) / f64::from(n);
            let h = ridge(u * 1.6);
            let px = r.left() + r.width() * u as f32;
            let top = r.top() + r.height() * (base - high * h) as f32;
            let foot = r.top() + r.height() * (base + 0.5) as f32;
            // snow lies down to one height, a little torn at its edge
            let edge = base - high * (0.45 + 0.05 * (u * 140.0).sin());
            let snow_to = (r.top() + r.height() * edge as f32).max(top);
            for (m, a, b, col) in [(&mut rock, top, foot, c), (&mut cap, top, snow_to, snow)] {
                m.colored_vertex(Pos2::new(px, a), col);
                m.colored_vertex(Pos2::new(px, b), col);
                if k > 0 {
                    let i = m.vertices.len() as u32;
                    m.add_triangle(i - 4, i - 3, i - 2);
                    m.add_triangle(i - 3, i - 2, i - 1);
                }
            }
        }
        painter.add(rock);
        painter.add(cap);
    }
}
