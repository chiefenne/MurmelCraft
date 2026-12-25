//! Sinking ships in the window: both seas as sheets of mesh cells in 3D,
//! the marmot on its rock behind its own sea, mouse and keys.

use egui::{Color32, Key, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, WidgetInfo};
use glam::{DAffine3, DVec3};
use murmel_engine::Camera;
use murmel_engine::theme::BurrowTokens;
use murmel_mesh::Bounds;

use super::marmot::{self, Arms};
use super::scene::{self, Scene, mix};
use super::ships::{Cell, Game, N, Phase, Seen, Ship, Shot};
use crate::i18n::I18n;
use crate::style::color;

/// How far each sea's middle lies from the middle of the table.
const ASIDE: f64 = 6.4;
/// The surface a click is taken at.
const TOP: f64 = 0.05;
/// How long a shot's splash or flash shows, in seconds.
const SPLASH_S: f64 = 0.9;

pub struct Table {
    pub game: Game,
    /// The cell the keyboard aims at, once an arrow was pressed.
    pub cursor: Option<Cell>,
    yaw: f64,
    pitch: f64,
    zoom: f64,
    /// Your ship being moved, and which of its cells is held.
    held: Option<(usize, usize)>,
}

/// A cell's name as called out: C4.
pub fn cell_name((c, r): Cell) -> String {
    format!("{}{}", char::from(b'A' + c as u8), r + 1)
}

fn middle(yours: bool, (c, r): Cell) -> DVec3 {
    let x = if yours { -ASIDE } else { ASIDE };
    DVec3::new(x - 4.5 + c as f64, 4.5 - r as f64, 0.0)
}

fn cell_under(yours: bool, p: DVec3) -> Option<Cell> {
    let x = p.x - if yours { -ASIDE } else { ASIDE } + 5.0;
    let y = 5.0 - p.y;
    let side = 0.0..N as f64;
    (side.contains(&x) && side.contains(&y)).then_some((x as usize, y as usize))
}

/// The height of the waves.
fn wave(p: DVec3, t: f64) -> f64 {
    0.06 * (0.8 * p.x + 1.3 * t).sin() + 0.05 * (1.1 * p.y - 0.9 * t).sin()
}

fn seen_key(s: Seen) -> &'static str {
    match s {
        Seen::Unknown => "burrow-cell-unknown",
        Seen::Water => "burrow-cell-water",
        Seen::Hit => "burrow-cell-hit",
        Seen::Sunk => "burrow-cell-sunk",
    }
}

impl Table {
    pub fn new(seed: u64) -> Self {
        Self {
            game: Game::new(seed),
            cursor: None,
            yaw: -90.0,
            pitch: 48.0,
            zoom: 1.0,
            held: None,
        }
    }

    fn camera(&self, rect: Rect) -> Camera {
        let mut cam = Camera {
            yaw_deg: -90.0,
            pitch_deg: 48.0,
            ..Camera::default()
        };
        // framed from the front, so turning the table keeps its size
        cam.fit(
            &Bounds {
                min: [-ASIDE - 5.6, -5.6, -0.5],
                max: [ASIDE + 5.6, 7.4, 1.6],
            },
            scene::aspect(rect),
        );
        cam.yaw_deg = self.yaw;
        cam.pitch_deg = self.pitch;
        cam.distance *= 0.93 * self.zoom;
        cam
    }

    /// Where a cell stands in the window (the tests click there).
    #[cfg(test)]
    pub fn place_of(&self, rect: Rect, yours: bool, c: Cell) -> Option<Pos2> {
        Scene::new(rect, self.camera(rect), 40.0).at(middle(yours, c) + DVec3::Z * TOP)
    }

    /// What the marmot (or the game) says now.
    pub fn words(&self, i18n: &I18n) -> String {
        let g = &self.game;
        match (g.phase, g.last) {
            (Phase::Setup, _) => i18n.tr("burrow-ships-setup"),
            (Phase::Won, _) => {
                i18n.tr_args("burrow-ships-won", &[("shots", i64::from(g.shots).into())])
            }
            (Phase::Lost, _) => i18n.tr("burrow-ships-lost"),
            (_, None) => i18n.tr("burrow-ships-first"),
            (_, Some(l)) => {
                let key = match (l.by_marmot, l.shot) {
                    (false, Shot::Water) => "burrow-ships-you-water",
                    (false, Shot::Hit) => "burrow-ships-you-hit",
                    (false, Shot::Sunk) => "burrow-ships-you-sunk",
                    (true, Shot::Water) => "burrow-ships-marmot-water",
                    (true, Shot::Hit) => "burrow-ships-marmot-hit",
                    (true, Shot::Sunk) => "burrow-ships-marmot-sunk",
                };
                i18n.tr_args(key, &[("cell", cell_name(l.cell).into())])
            }
        }
    }

    /// The keys of the game pressed since the last frame.
    pub fn keys(&mut self, pressed: &[Key], now: f64) {
        for k in pressed {
            let (c, r) = self.cursor.unwrap_or((4, 4));
            match k {
                Key::ArrowLeft => self.cursor = Some((c.saturating_sub(1), r)),
                Key::ArrowRight => self.cursor = Some(((c + 1).min(N - 1), r)),
                Key::ArrowUp => self.cursor = Some((c, r.saturating_sub(1))),
                Key::ArrowDown => self.cursor = Some((c, (r + 1).min(N - 1))),
                Key::Enter | Key::Space if self.game.phase == Phase::Setup => {
                    self.game.start();
                    self.cursor = Some((c, r));
                }
                Key::Enter | Key::Space => {
                    if let Some(at) = self.cursor {
                        self.game.shoot(at, now);
                    }
                }
                _ => {}
            }
        }
    }

    /// Draw the table into `rect` and take the mouse; the response is the
    /// canvas.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &BurrowTokens,
        p: &murmel_engine::theme::Palette,
        i18n: &I18n,
    ) -> egui::Response {
        let now = ui.input(|i| i.time);
        self.game.tick(now);
        let resp = ui.interact(
            rect,
            ui.scope_id().with("burrow-ships"),
            Sense::click_and_drag(),
        );
        let mut s = Scene::new(rect, self.camera(rect), 40.0);
        let hover = self.mouse(ui, &resp, &s, now);

        let label = color(p.text_secondary);
        for yours in [true, false] {
            self.sea(&mut s, yours, now, t);
            self.letters(&mut s, yours, label);
        }
        self.ships(&mut s, now, t, hover);
        self.splash(&mut s, now, t);
        let aim = hover
            .filter(|(yours, _)| !yours)
            .map(|(_, c)| c)
            .or(self.cursor);
        if let Some(c) = aim
            && self.game.phase == Phase::You
        {
            let m = middle(false, c);
            let z = wave(m, now) + 0.04;
            let ring: Vec<Pos2> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                .iter()
                .filter_map(|(x, y)| s.at(m + DVec3::new(*x, *y, z)))
                .collect();
            s.layer = 3;
            s.mark(
                m,
                Shape::closed_line(ring, Stroke::new(3.0, color(p.accent))),
            );
            if hover.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        }
        self.rock(&mut s, now, t);
        s.paint(&ui.painter_at(rect));

        let mut about = format!("{}. {}", i18n.tr("burrow-ships-title"), self.words(i18n));
        if let Some(c) = self.cursor {
            about.push(' ');
            about.push_str(&i18n.tr_args(
                "burrow-ships-cursor",
                &[
                    ("cell", cell_name(c).into()),
                    ("seen", i18n.tr(seen_key(self.game.marmots.seen(c))).into()),
                ],
            ));
        }
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, about.clone()));
        resp
    }

    /// Clicks shoot, turn a ship or start nothing; drags move a ship
    /// while you set up, else turn the table; the wheel comes closer.
    fn mouse(
        &mut self,
        ui: &Ui,
        resp: &egui::Response,
        s: &Scene,
        now: f64,
    ) -> Option<(bool, Cell)> {
        let under = |pos: Pos2| {
            let p = s.on_plane(pos, TOP)?;
            [true, false]
                .into_iter()
                .find_map(|yours| cell_under(yours, p).map(|c| (yours, c)))
        };
        let setup = self.game.phase == Phase::Setup;
        if resp.drag_started() {
            self.held = ui
                .input(|i| i.pointer.press_origin())
                .and_then(under)
                .filter(|(yours, _)| *yours && setup)
                .and_then(|(_, c)| {
                    let k = self.game.yours.ship_at(c)?;
                    let part = self.game.yours.ships[k].cells().position(|x| x == c)?;
                    Some((k, part))
                });
        }
        if resp.dragged() {
            let to = resp.interact_pointer_pos().and_then(under);
            match (self.held, to) {
                (Some((k, part)), Some((true, (c, r)))) => {
                    let ship = self.game.yours.ships[k];
                    let at = if ship.down {
                        r.checked_sub(part).map(|r| (c, r))
                    } else {
                        c.checked_sub(part).map(|c| (c, r))
                    };
                    if let Some(at) = at {
                        self.game.place(k, Ship { at, ..ship });
                    }
                }
                (Some(_), _) => {}
                (None, _) => {
                    let d = resp.drag_delta();
                    self.yaw = (self.yaw - f64::from(d.x) * 0.25).clamp(-150.0, -30.0);
                    self.pitch = (self.pitch + f64::from(d.y) * 0.25).clamp(24.0, 88.0);
                }
            }
        }
        if resp.drag_stopped() {
            self.held = None;
        }
        let hover = resp.hover_pos().and_then(under);
        if resp.hovered() {
            let wheel = ui.input(|i| f64::from(i.smooth_scroll_delta.y));
            self.zoom = (self.zoom * (-wheel * 0.002).exp()).clamp(0.45, 1.5);
        }
        if resp.clicked()
            && let Some((yours, c)) = resp.interact_pointer_pos().and_then(under)
        {
            if yours && setup {
                if let Some(k) = self.game.yours.ship_at(c) {
                    self.game.turn(k);
                }
            } else if !yours {
                self.cursor = None;
                self.game.shoot(c, now);
            }
        }
        hover
    }

    fn sea(&self, s: &mut Scene, yours: bool, now: f64, t: &BurrowTokens) {
        let fleet = if yours {
            &self.game.yours
        } else {
            &self.game.marmots
        };
        let edge = color(t.sea_edge);
        for c in 0..N {
            for r in 0..N {
                let m = middle(yours, (c, r));
                let seen = fleet.seen((c, r));
                let (fill, lift) = match seen {
                    Seen::Unknown => (color(t.sea), 0.0),
                    Seen::Water => (color(t.water), -0.12),
                    Seen::Hit => (color(t.hit), 0.06),
                    Seen::Sunk => (color(t.sunk), -0.06),
                };
                let z = wave(m, now) + lift;
                s.layer = 0;
                s.block(
                    DAffine3::IDENTITY,
                    [m.x - 0.5, m.y - 0.5, -0.9],
                    [m.x + 0.5, m.y + 0.5, z],
                    fill,
                    Some(edge),
                );
                // a shape beside the colour, for eyes that see red and
                // blue alike: a drop on water, a cross on a hit
                s.layer = 1;
                let top = DVec3::new(m.x, m.y, z);
                let at = |s: &Scene, x: f64, y: f64| s.at(top + DVec3::new(x, y, 0.01));
                let mark = Stroke::new(2.0, color(t.foam));
                match seen {
                    Seen::Water if fleet.shot_at((c, r)) => {
                        let ring: Vec<Pos2> = (0..14)
                            .filter_map(|k| {
                                let a = f64::from(k) / 14.0 * std::f64::consts::TAU;
                                at(s, 0.16 * a.cos(), 0.16 * a.sin())
                            })
                            .collect();
                        s.mark(top, Shape::closed_line(ring, mark));
                    }
                    Seen::Hit => {
                        for d in [1.0, -1.0] {
                            let ends = (at(s, -0.24, -0.24 * d), at(s, 0.24, 0.24 * d));
                            if let (Some(a), Some(b)) = ends {
                                s.mark(top, Shape::line_segment([a, b], mark));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A to J along the front, 1 to 10 down the outer side.
    fn letters(&self, s: &mut Scene, yours: bool, c: Color32) {
        s.layer = 0;
        let mut write = |p: DVec3, text: String| {
            s.text(p, text, 13.0, c);
        };
        for k in 0..N {
            let front = middle(yours, (k, N - 1)) - DVec3::new(0.0, 0.8, 1.2);
            write(front, char::from(b'A' + k as u8).to_string());
            let out = if yours { -0.95 } else { 0.95 };
            let col = if yours { 0 } else { N - 1 };
            write(
                middle(yours, (col, k)) + DVec3::X * out,
                (k + 1).to_string(),
            );
        }
    }

    fn ships(&self, s: &mut Scene, now: f64, t: &BurrowTokens, hover: Option<(bool, Cell)>) {
        s.layer = 2;
        let over = self.game.phase == Phase::Lost;
        for yours in [true, false] {
            let fleet = if yours {
                &self.game.yours
            } else {
                &self.game.marmots
            };
            for (k, ship) in fleet.ships.iter().enumerate() {
                let sunk = fleet.is_sunk(k);
                // the marmot's ships show once sunk, or when it has won
                if !yours && !sunk && !over {
                    continue;
                }
                let a = middle(yours, ship.at);
                let last = ship.cells().last().unwrap_or(ship.at);
                let mid = (a + middle(yours, last)) * 0.5;
                let grabbed = yours
                    && self.game.phase == Phase::Setup
                    && (self.held.is_some_and(|(h, _)| h == k)
                        || self.held.is_none()
                            && hover.is_some_and(|(y, c)| y && fleet.ship_at(c) == Some(k)));
                let z = wave(mid, now) + if grabbed { 0.25 } else { 0.0 };
                let mut tf = DAffine3::from_translation(DVec3::new(mid.x, mid.y, z));
                if ship.down {
                    tf *= DAffine3::from_rotation_z(-std::f64::consts::FRAC_PI_2);
                }
                tf *= if sunk {
                    // on its side, half under water
                    DAffine3::from_translation(DVec3::new(0.0, 0.0, -0.06))
                        * DAffine3::from_rotation_x(0.55)
                } else {
                    DAffine3::from_rotation_x(0.05 * (1.1 * now + k as f64).sin())
                };
                vessel(s, tf, ship.len, sunk, t);
                for c in ship.cells() {
                    if fleet.shot_at(c) && !sunk {
                        fire(s, middle(yours, c) + DVec3::Z * (z + 0.2), now, t);
                    }
                }
            }
        }
    }

    fn splash(&self, s: &mut Scene, now: f64, t: &BurrowTokens) {
        let Some(l) = self.game.last else { return };
        let age = (now - l.at) / SPLASH_S;
        if !(0.0..1.0).contains(&age) {
            return;
        }
        s.layer = 3;
        let m = middle(l.by_marmot, l.cell);
        let c = if l.shot == Shot::Water {
            color(t.foam)
        } else {
            color(t.flame)
        };
        for k in 0..9 {
            let a = f64::from(k) / 9.0 * std::f64::consts::TAU;
            let out = 0.12 + 0.55 * age;
            let z = 2.6 * age * (1.0 - age) * if k % 2 == 0 { 1.0 } else { 0.65 };
            let r = 0.09 * (1.0 - age) + 0.02;
            s.ball(
                DAffine3::IDENTITY,
                [m.x + out * a.cos(), m.y + out * a.sin(), 0.1 + z],
                [r, r, r],
                c,
                4,
            );
        }
    }

    /// The marmot on its rock behind its sea.
    fn rock(&self, s: &mut Scene, now: f64, t: &BurrowTokens) {
        s.layer = 0;
        let ring = |r: f64, z: f64, turn: f64| -> Vec<DVec3> {
            (0..9)
                .map(|k| {
                    let a = f64::from(k) / 9.0 * std::f64::consts::TAU + turn;
                    let r = r * (1.0 + 0.13 * (f64::from(k) * 2.3).sin());
                    DVec3::new(ASIDE + r * a.cos(), 6.5 + r * a.sin(), z)
                })
                .collect()
        };
        let stone = color(t.rock);
        let line = Some(mix(stone, color(t.sea_edge), 0.5));
        s.loft(&ring(1.25, -0.9, 0.0), &ring(1.0, 0.1, 0.1), stone, line);
        s.loft(&ring(0.98, 0.1, 0.1), &ring(0.72, 0.55, 0.3), stone, line);
        let fresh = self.game.last.is_some_and(|l| now - l.at < 1.4);
        let glad = match (self.game.phase, self.game.last) {
            (Phase::Lost, _) => true,
            (_, Some(l)) => fresh && l.by_marmot && l.shot != Shot::Water,
            _ => false,
        };
        let arms = if glad {
            Arms::Up
        } else if self.game.phase == Phase::Marmot {
            Arms::Point
        } else {
            Arms::Rest
        };
        let hop = if glad {
            0.22 * (9.0 * now).sin().abs()
        } else {
            0.0
        };
        // it looks at your sea while it aims, else about
        let look = if self.game.phase == Phase::Marmot {
            -0.75
        } else {
            0.35 * (0.6 * now).sin()
        };
        s.layer = 1;
        marmot::draw(
            s,
            DAffine3::from_translation(DVec3::new(ASIDE, 6.5, 0.53 + hop))
                * DAffine3::from_scale(DVec3::splat(2.6)),
            arms,
            look,
            t,
        );
    }
}

/// A ship of `len` cells along x, its waterline at z = 0.
fn vessel(s: &mut Scene, tf: DAffine3, len: usize, sunk: bool, t: &BurrowTokens) {
    let wreck = |c: Color32| {
        if sunk { mix(c, color(t.sunk), 0.55) } else { c }
    };
    let (hull, deck) = (wreck(color(t.hull)), wreck(color(t.deck)));
    let dark = mix(hull, color(t.sea_edge), 0.45);
    let half = len as f64 / 2.0 - 0.14;
    if len == 2 {
        // a submarine
        s.ball(tf, [0.0, 0.0, 0.06], [half, 0.21, 0.17], dark, 8);
        s.block(
            tf,
            [-0.16, -0.08, 0.16],
            [0.16, 0.08, 0.42],
            hull,
            Some(dark),
        );
        s.bar(tf, [0.06, 0.0, 0.4], [0.06, 0.0, 0.62], 0.025, 0.025, dark);
        return;
    }
    let outline = |w: f64, l: f64, z: f64| -> Vec<DVec3> {
        [
            (-l, -w * 0.7),
            (-l + 0.22, -w),
            (l - 0.62, -w),
            (l, 0.0),
            (l - 0.62, w),
            (-l + 0.22, w),
            (-l, w * 0.7),
        ]
        .map(|(x, y)| tf.transform_point3(DVec3::new(x, y, z)))
        .into()
    };
    s.loft(
        &outline(0.2, half - 0.12, -0.02),
        &outline(0.3, half, 0.26),
        hull,
        Some(dark),
    );
    let bridge = half * 0.42;
    s.block(
        tf,
        [-bridge, -0.17, 0.26],
        [bridge * 0.7, 0.17, 0.42],
        deck,
        Some(dark),
    );
    s.block(
        tf,
        [bridge * 0.1, -0.12, 0.42],
        [bridge * 0.6, 0.12, 0.62],
        deck,
        Some(dark),
    );
    for k in 0..len - 2 {
        let x = -bridge * 0.75 + 0.36 * k as f64;
        s.bar(
            tf,
            [x, 0.0, 0.42],
            [x - 0.04, 0.0, 0.76],
            0.085,
            0.075,
            dark,
        );
    }
    // a gun ahead of the bridge
    let gun = bridge * 0.7 + 0.2;
    s.ball(tf, [gun, 0.0, 0.3], [0.12, 0.1, 0.09], deck, 5);
    s.bar(
        tf,
        [gun + 0.05, 0.0, 0.33],
        [gun + 0.32, 0.0, 0.4],
        0.025,
        0.02,
        dark,
    );
}

fn fire(s: &mut Scene, at: DVec3, now: f64, t: &BurrowTokens) {
    for (k, c) in [color(t.flame), color(t.hit)].into_iter().enumerate() {
        let k = k as f64;
        let h = 0.42 - 0.12 * k + 0.08 * (11.0 * now + 2.0 * k + at.x).sin();
        let x = 0.09 * k;
        s.bar(
            DAffine3::from_translation(at),
            [x, 0.05 * k, 0.0],
            [x + 0.04 * (7.0 * now + at.y).sin(), 0.05 * k, h],
            0.13 - 0.03 * k,
            0.01,
            c,
        );
    }
}
