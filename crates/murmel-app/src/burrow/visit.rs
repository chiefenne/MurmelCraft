//! Short visits over the view as it is: the marmot looks out from behind
//! the model, the Föhn sweeps through the window, snow settles on what is
//! drawn. Nothing here touches the session: the model is drawn as ever,
//! on a clear ground for as long as something has to pass behind it, and
//! exported pictures know nothing of it.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use glam::{DAffine3, DVec3};
use murmel_engine::pick::pick;
use murmel_engine::theme::{BurrowTokens, Palette};
use murmel_engine::{Camera, Projection, Surface};

use super::marmot::{self, Arms};
use super::scene::{Scene, aspect, mix};
use super::ships::Rng;
use crate::app::MurmelApp;
use crate::style::color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Marmot,
    Foehn,
    Snow,
}

impl Kind {
    /// How long it stays (s).
    fn stays(self) -> f64 {
        match self {
            Self::Marmot => 8.5,
            Self::Foehn => 8.0,
            Self::Snow => 20.0,
        }
    }

    /// Something of it passes behind the model.
    fn behind(self) -> bool {
        self != Self::Snow
    }
}

/// Where the marmot comes up: the height of the model's upper edge there,
/// and how tall the marmot may be without its feet showing below.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Post {
    edge: Pos2,
    tall: f32,
}

/// Snow that lies on the model.
struct Heap {
    at: DVec3,
    normal: DVec3,
    /// When it fell (s after the start).
    since: f64,
}

pub struct Visit {
    pub kind: Kind,
    since: Option<f64>,
    rng: Rng,
    posts: Option<[Post; 2]>,
    heaps: Vec<Heap>,
}

/// Most heaps on the model at once.
const HEAPS: usize = 5000;
/// How long a frame may look for places where snow lies (s).
const LOOK_S: f64 = 0.004;
/// Snow falls until here, then it melts (s).
const MELTS: f64 = 15.0;

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number between 0 and 1 that belongs to `k`.
fn scatter(k: u64) -> f64 {
    ((k as f64 * 12.9898 + 4.1).sin() * 43758.5453).rem_euclid(1.0)
}

fn at(rect: Rect, ndc: [f64; 2]) -> Pos2 {
    rect.center()
        + Vec2::new(
            (0.5 * ndc[0]) as f32 * rect.width(),
            (-0.5 * ndc[1]) as f32 * rect.height(),
        )
}

/// Two places at the upper edge of what is drawn, right and left of its
/// middle, each where the edge is flat and enough of the model lies below
/// to hide a marmot. The lower edge of the window when there is none.
fn posts(rect: Rect, cam: &Camera, surface: Option<&Surface>) -> [Post; 2] {
    const COLS: usize = 48;
    const ROWS: usize = 30;
    let tall = (0.32 * rect.height()).clamp(60.0, 230.0);
    let (cw, rh) = (rect.width() / COLS as f32, rect.height() / ROWS as f32);
    // per column: the first row of the model and how many follow it
    let column = |c: usize| -> Option<(usize, usize)> {
        let s = surface?;
        let hit = |r: usize| {
            let ndc = [
                (c as f64 + 0.5) / COLS as f64 * 2.0 - 1.0,
                1.0 - (r as f64 + 0.5) / ROWS as f64 * 2.0,
            ];
            pick(s, cam, ndc, aspect(rect)).is_some()
        };
        let top = (0..ROWS).find(|&r| hit(r))?;
        Some((top, (top..ROWS).take_while(|&r| hit(r)).count()))
    };
    let columns: Vec<_> = (0..COLS).map(column).collect();
    [0.62f32, 0.36].map(|want| {
        let best = (2..COLS - 2)
            .filter_map(|c| {
                let near = &columns[c - 1..=c + 1];
                let (mut top, mut low, mut deep) = (ROWS, 0, ROWS);
                for n in near {
                    let (t, d) = (*n)?;
                    (top, low, deep) = (top.min(t), low.max(t), deep.min(d));
                }
                let room = (deep as f32 * rh / 1.1).min(tall);
                // its head has to fit above the edge, and it wants to be seen
                if (top as f32) * rh < 0.6 * room || room < 40.0 {
                    return None;
                }
                let away = (c as f32 / COLS as f32 - want).abs();
                let cost = (low - top) as f32 * 0.08 + away + (tall - room) / tall;
                Some((cost, c, low, room))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((_, c, low, room)) => Post {
                edge: Pos2::new(
                    rect.left() + (c as f32 + 0.5) * cw,
                    rect.top() + low as f32 * rh,
                ),
                tall: room,
            },
            None => Post {
                edge: Pos2::new(rect.left() + want * rect.width(), rect.bottom()),
                tall,
            },
        }
    })
}

/// How far the marmot is up (0 hidden, 1 out to the belly), which way it
/// looks, and its arms, `t` seconds into the visit; first at one post,
/// then at the other.
fn peek(t: f64) -> (usize, f64, f64, Arms) {
    if t < 3.6 {
        let up = 0.62 * smooth(t / 0.7) * smooth((3.6 - t) / 0.35);
        let look = -0.9 * smooth((t - 0.9) / 0.3) + 1.7 * smooth((t - 1.9) / 0.4);
        (0, up, look, Arms::Rest)
    } else {
        let t = t - 4.0;
        let up = smooth(t / 0.4) * smooth((4.4 - t) / 0.5);
        let wave = t > 1.0 && t < 3.4 && (t * 2.6).fract() < 0.62;
        (1, up, 0.0, if wave { Arms::Up } else { Arms::Rest })
    }
}

/// A marmot on the screen: its feet at `foot`, `tall` points high, turned
/// about the line of sight by `spin`.
fn draw_marmot(
    painter: &Painter,
    foot: Pos2,
    tall: f32,
    spin: f64,
    look: f64,
    arms: Arms,
    t: &BurrowTokens,
) {
    // a square window of its own, 2.4 marmots wide
    let side = 2.4 * tall;
    let mid = foot - Vec2::new(0.0, 0.5 * tall);
    let cam = Camera {
        target: [0.0, 0.0, 0.5],
        distance: 1.2 / (0.5 * 30.0f64.to_radians()).tan(),
        yaw_deg: -90.0,
        pitch_deg: 4.0,
        projection: Projection::Orthographic,
        ..Camera::default()
    };
    let mut s = Scene::new(Rect::from_center_size(mid, Vec2::splat(side)), cam, 3.0);
    let about = DVec3::Z * 0.5;
    let tf = DAffine3::from_translation(about)
        * DAffine3::from_rotation_y(spin)
        * DAffine3::from_translation(-about)
        * DAffine3::from_rotation_z(0.25 * look);
    marmot::draw(&mut s, tf, arms, 0.75 * look, t);
    s.paint(painter);
}

/// A filled strip between two lines of points.
fn strip(painter: &Painter, pairs: &[(Pos2, Pos2, Color32)]) {
    let mut m = egui::Mesh::default();
    for (k, &(a, b, c)) in pairs.iter().enumerate() {
        m.colored_vertex(a, c);
        m.colored_vertex(b, c);
        if k > 0 {
            let i = 2 * k as u32;
            m.add_triangle(i - 2, i - 1, i);
            m.add_triangle(i - 1, i, i + 1);
        }
    }
    painter.add(m);
}

/// The clouds of a Föhn day: smooth long lenses, one over the other.
fn lenses(painter: &Painter, r: Rect, t: f64, fade: f64, p: &Palette, tk: &BurrowTokens) {
    let sky = color(p.viewport_top);
    for k in 0..6u64 {
        let x = scatter(k) + (0.010 + 0.012 * scatter(k + 20)) * t - 0.05;
        let mid = Pos2::new(
            r.left() + r.width() * x as f32,
            r.top() + r.height() * (0.07 + 0.30 * scatter(k + 40)) as f32,
        );
        let wide = r.width() * (0.10 + 0.10 * scatter(k + 60)) as f32;
        for n in 0..3 {
            let n = n as f32;
            let (w, h) = (wide * (1.0 - 0.22 * n), wide * 0.085);
            let c = mid + Vec2::new(0.1 * wide * n, -0.9 * h * n);
            let tint = mix(color(tk.snow_shadow), color(tk.snow), 0.35 + 0.3 * n);
            let tint = mix(sky, tint, 0.75).gamma_multiply(fade as f32);
            let pairs: Vec<_> = (0..=24)
                .map(|i| {
                    let u = i as f32 / 12.0 - 1.0;
                    let up = (1.0 - u * u).max(0.0).powf(0.8);
                    let x = c.x + u * w;
                    (
                        Pos2::new(x, c.y - h * up),
                        Pos2::new(x, c.y + 0.35 * h * up),
                        tint,
                    )
                })
                .collect();
            strip(painter, &pairs);
        }
    }
}

/// Gusts, leaves and the one who should have held on.
fn storm(painter: &Painter, r: Rect, t: f64, p: &Palette, tk: &BurrowTokens) {
    let ink = color(p.text_primary);
    // each gust runs across once and comes again further down
    for k in 0..34u64 {
        let pace = 1.1 + 1.3 * scatter(k + 3);
        let s = t * pace - 2.0 * scatter(k + 11);
        if s < 0.0 || t > 6.6 + scatter(k) {
            continue;
        }
        let round = s.floor() as u64;
        let head = s.fract() * 1.5 - 0.1;
        let y0 = scatter(k * 31 + round * 7 + 1);
        let curl = 0.02 + 0.03 * scatter(k + 90);
        let pairs: Vec<_> = (0..=30)
            .map(|i| {
                let u = f64::from(i) / 30.0;
                let x = head - 0.32 * (1.0 - u);
                let y = y0 + curl * (7.0 * x + k as f64).sin() - 0.05 * x;
                let at = Pos2::new(
                    r.left() + r.width() * x as f32,
                    r.top() + r.height() * y as f32,
                );
                let half = Vec2::new(0.0, (1.5 * u * (1.0 - u) * 4.0) as f32 * 0.8);
                let c = ink.gamma_multiply((0.55 * u) as f32);
                (at - half, at + half, c)
            })
            .collect();
        strip(painter, &pairs);
    }
    for k in 0..46u64 {
        let s = t * (0.55 + 0.6 * scatter(k + 5)) - 1.6 * scatter(k + 17) - 0.2;
        if s < 0.0 || s > 1.0 + (6.0 - t).max(0.0) {
            continue;
        }
        let round = s.floor() as u64;
        let x = s.fract() * 1.2 - 0.1;
        let y = scatter(k * 17 + round * 5) + 0.09 * (9.0 * x + 2.0 * k as f64).sin() - 0.12 * x;
        let mid = Pos2::new(
            r.left() + r.width() * x as f32,
            r.top() + r.height() * y as f32,
        );
        let turn = 11.0 * t * (0.5 + scatter(k + 1)) + k as f64;
        // a leaf turns about its rib too, so it grows thin and wide
        let size = 6.0 + 7.0 * scatter(k + 71) as f32;
        let thin = (1.7 * turn).cos().abs().max(0.15) as f32;
        let (sin, cos) = (turn.sin() as f32, turn.cos() as f32);
        let leaf = [
            (-1.0, 0.0),
            (-0.35, -0.42),
            (0.4, -0.34),
            (1.0, 0.0),
            (0.4, 0.34),
            (-0.35, 0.42),
        ]
        .map(|(a, b): (f32, f32)| {
            let (a, b) = (a * size, b * size * thin);
            mid + Vec2::new(a * cos - b * sin, a * sin + b * cos)
        });
        let c = [tk.flame, tk.hit, tk.fur, tk.fir][k as usize % 4];
        painter.add(Shape::convex_polygon(leaf.into(), color(c), Stroke::NONE));
    }
    let s = (t - 2.6) / 2.6;
    if (0.0..1.0).contains(&s) {
        let tall = (0.2 * r.height()).clamp(50.0, 150.0);
        let foot = Pos2::new(
            r.left() + (r.width() + 3.0 * tall) * s as f32 - 1.5 * tall,
            r.top() + r.height() * (0.62 - 0.34 * (3.0 * s).sin() + 0.1 * (11.0 * s).sin()) as f32,
        );
        draw_marmot(painter, foot, tall, 7.5 * t, 0.4, Arms::Up, tk);
    }
}

/// Flakes in the air and the drift at the lower edge of the window.
fn flakes(painter: &Painter, r: Rect, t: f64, tk: &BurrowTokens) {
    let snow = color(tk.snow);
    let edge = color(tk.snow_shadow);
    let deep = smooth(t / MELTS) * smooth((Kind::Snow.stays() - t) / 4.0);
    let drift = |u: f64| {
        let wave = 0.6 + 0.25 * (5.1 * u + 1.0).sin() + 0.15 * (13.0 * u).sin();
        (0.075 * f64::from(r.height()) * deep * wave) as f32
    };
    let pairs = |down: f32, c: Color32| -> Vec<_> {
        (0..=80)
            .map(|k| {
                let u = f64::from(k) / 80.0;
                let x = r.left() + r.width() * u as f32;
                let h = drift(u);
                (
                    Pos2::new(x, r.bottom() - h + down.min(h)),
                    Pos2::new(x, r.bottom()),
                    c,
                )
            })
            .collect()
    };
    strip(painter, &pairs(0.0, snow));
    strip(painter, &pairs(6.0, mix(snow, edge, 0.25)));
    for k in 0..420u64 {
        let near = scatter(k + 9);
        let fall = 0.07 + 0.13 * near;
        // each flake starts at its own time above the window
        let s = fall * t - 1.4 * scatter(k) * fall / 0.2;
        if s < 0.0 {
            continue;
        }
        let begun = t - s.fract() / fall;
        if begun > MELTS - 3.0 {
            continue;
        }
        let round = s.floor() as u64;
        let u = scatter(k * 13 + round * 3 + 2) + 0.012 * (1.3 * t + k as f64).sin();
        let at = Pos2::new(
            r.left() + r.width() * u as f32,
            r.top() + r.height() * (s.fract() * 1.04 - 0.02) as f32,
        );
        let size = 1.2 + 2.6 * near as f32;
        painter.circle_filled(at, size + 0.8, edge.gamma_multiply(0.5));
        painter.circle_filled(at, size, snow);
    }
}

impl Visit {
    pub fn new(kind: Kind, seed: u64) -> Self {
        Self {
            kind,
            since: None,
            rng: Rng::new(seed),
            posts: None,
            heaps: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn skip(&mut self, seconds: f64) {
        self.since = self.since.map(|s| s - seconds);
    }

    #[cfg(test)]
    pub fn lies(&self) -> usize {
        self.heaps.len()
    }

    /// Look at a few places of the picture and let snow lie where the
    /// model faces the sky and nothing hangs over it.
    fn settle(&mut self, t: f64, rect: Rect, cam: &Camera, s: &Surface) {
        let start = std::time::Instant::now();
        let origin = DVec3::from(s.origin);
        let corner = |i: u32| DVec3::from(s.positions[i as usize].map(f64::from)) + origin;
        let mut any = || self.rng.below(1 << 20) as f64 / f64::from(1 << 20);
        for _ in 0..160 {
            if self.heaps.len() >= HEAPS || start.elapsed().as_secs_f64() > LOOK_S {
                break;
            }
            let ndc = [2.0 * any() - 1.0, 2.0 * any() - 1.0];
            let Some(hit) = pick(s, cam, ndc, aspect(rect)) else {
                continue;
            };
            let k = 3 * hit.triangle as usize;
            let Some(&[a, b, c]) = s.indices.get(k..k + 3) else {
                continue;
            };
            let (a, b, c) = (corner(a), corner(b), corner(c));
            let mut normal = (b - a).cross(c - a).normalize_or_zero();
            let p = DVec3::from(hit.point);
            // the side that is seen
            if normal.dot(cam.ray(ndc, aspect(rect)).1) > 0.0 {
                normal = -normal;
            }
            if normal.z < 0.55 {
                continue;
            }
            // straight down onto it
            let down = Camera {
                target: hit.point,
                distance: 4.0 * s.radius.max(1e-9),
                pitch_deg: 90.0,
                projection: Projection::Orthographic,
                ..Camera::default()
            };
            let open =
                pick(s, &down, [0.0; 2], 1.0).is_none_or(|h| h.point[2] <= p.z + 1e-3 * s.radius);
            if open {
                self.heaps.push(Heap {
                    at: p,
                    normal,
                    since: t,
                });
            }
        }
    }

    /// The snow on the model: a blue under-side and a white cover a
    /// little higher, so many small heaps read as one blanket.
    fn blanket(
        &self,
        painter: &Painter,
        t: f64,
        rect: Rect,
        cam: &Camera,
        s: &Surface,
        tk: &BurrowTokens,
    ) {
        let project = cam.projector(s.origin, s.radius, aspect(rect));
        let melt = smooth((Kind::Snow.stays() - t) / 4.5);
        let (snow, edge) = (color(tk.snow), color(tk.snow_shadow));
        let r = 0.022 * s.radius;
        let eye = cam.eye();
        for (lift, c) in [(0.1, mix(snow, edge, 0.6)), (0.75, snow)] {
            let mut m = egui::Mesh::default();
            for h in &self.heaps {
                let to_eye = if cam.is_orthographic() {
                    cam.to_eye()
                } else {
                    eye - h.at
                };
                // the view was turned: what now faces away is not seen
                if h.normal.dot(to_eye) <= 0.0 {
                    continue;
                }
                let grown = smooth((t - h.since) / 2.5) * melt;
                let r = r * grown;
                let mid = h.at + DVec3::Z * (lift * r);
                let (u, v) = h.normal.any_orthonormal_pair();
                let first = m.vertices.len() as u32;
                let ring: Option<Vec<Pos2>> = (0..7)
                    .map(|k| {
                        let a = f64::from(k) / 7.0 * std::f64::consts::TAU;
                        let q = mid + (u * a.cos() + v * a.sin()) * r;
                        project(q.into()).map(|n| at(rect, n))
                    })
                    .collect();
                for q in ring.unwrap_or_default() {
                    m.colored_vertex(q, c);
                }
                for k in 2..(m.vertices.len() as u32).saturating_sub(first) {
                    m.add_triangle(first, first + k - 1, first + k);
                }
            }
            painter.add(m);
        }
    }
}

impl MurmelApp {
    /// What passes behind the model, drawn before it; `true` when the
    /// model has to be drawn on a clear ground for it.
    pub(crate) fn visit_behind(
        &mut self,
        painter: &Painter,
        rect: Rect,
        p: &Palette,
        cam: &Camera,
    ) -> bool {
        let Some(mut v) = self.burrow.visit.take() else {
            return false;
        };
        let t = self.now - *v.since.get_or_insert(self.now);
        if t > v.kind.stays() {
            painter.ctx().request_repaint();
            return false;
        }
        let tk = &self.session.tokens.burrow;
        if v.kind.behind() {
            super::backdrop(
                painter,
                rect,
                color(p.viewport_top),
                color(p.viewport_bottom),
            );
        }
        match v.kind {
            Kind::Marmot => {
                let posts = *v
                    .posts
                    .get_or_insert_with(|| posts(rect, cam, self.session.surface()));
                let (which, up, look, arms) = peek(t);
                if up > 0.0 {
                    let Post { edge, tall } = posts[which];
                    // out to the belly shows six tenths of it
                    let foot = edge + Vec2::new(0.0, tall * (1.06 - 0.66 * up) as f32);
                    draw_marmot(painter, foot, tall, 0.0, look, arms, tk);
                    if arms == Arms::Up {
                        painter.text(
                            edge + Vec2::new(0.45 * tall, -0.3 * tall),
                            Align2::LEFT_CENTER,
                            self.i18n.tr("burrow-whistle"),
                            FontId::proportional((0.13 * tall).max(13.0)),
                            color(p.text_primary),
                        );
                    }
                }
            }
            Kind::Foehn => {
                let fade = smooth(t / 1.2) * smooth((v.kind.stays() - t) / 1.2);
                lenses(painter, rect, t, fade, p, tk);
            }
            Kind::Snow => {}
        }
        let behind = v.kind.behind();
        self.burrow.visit = Some(v);
        painter.ctx().request_repaint();
        behind
    }

    /// What passes in front of the model, under legends and handles.
    pub(crate) fn visit_front(&mut self, painter: &Painter, rect: Rect, p: &Palette, cam: &Camera) {
        let Some(mut v) = self.burrow.visit.take() else {
            return;
        };
        let t = self.now - v.since.unwrap_or(self.now);
        let tk = &self.session.tokens.burrow;
        match v.kind {
            Kind::Marmot => {}
            Kind::Foehn => storm(painter, rect, t, p, tk),
            Kind::Snow => {
                if let Some(s) = self.session.surface() {
                    if t > 1.5 && t < MELTS {
                        v.settle(t, rect, cam, s);
                    }
                    v.blanket(painter, t, rect, cam, s, tk);
                }
                flakes(painter, rect, t, tk);
            }
        }
        self.burrow.visit = Some(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: at both posts the marmot starts and ends hidden, and it
    /// comes out in between. Breaks if a timing left it standing when the
    /// visit ends: it would vanish in plain sight.
    #[test]
    fn it_comes_and_goes_unseen() {
        for t in [0.0, 3.6, 4.0, Kind::Marmot.stays()] {
            assert!(peek(t).1 < 1e-9, "{t}");
        }
        assert!(peek(1.5).1 > 0.6 && peek(6.0).1 > 0.99);
        assert_eq!((peek(1.5).0, peek(6.0).0), (0, 1));
    }

    /// Invariant: with nothing drawn it comes up from the lower edge of
    /// the window, the first post right of the second. Breaks if a
    /// missing surface left the marmot in the middle of nowhere.
    #[test]
    fn without_a_model_the_window_hides_it() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(800.0, 600.0));
        let [a, b] = posts(rect, &Camera::default(), None);
        assert_eq!((a.edge.y, b.edge.y), (620.0, 620.0));
        assert!(a.edge.x > b.edge.x);
    }
}
