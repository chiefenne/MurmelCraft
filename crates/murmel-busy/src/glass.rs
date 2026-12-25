//! The beer glass. The glass itself is drawn once per size by resvg from
//! our own SVG files (`assets/busy`), its back and its front; the beer,
//! the bubbles and the foam are painted between them on every frame, so
//! any level costs a few triangles.

use std::collections::HashMap;

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, pos2, vec2};
use resvg::{tiny_skia, usvg};

use crate::Shown;

/// The drawing's own size; everything below is in its units.
const W: f32 = 212.0;
const H: f32 = 284.0;
/// The inside of the glass: walls, bottom, and the rim.
const LEFT: f32 = 31.0;
const RIGHT: f32 = 141.0;
const BOTTOM: f32 = 248.0;
const RIM: f32 = 52.0;
/// The surface of the beer in a full glass; the foam stands above it.
const FULL: f32 = 74.0;
/// The rounded corner of the inside.
const CORNER: f32 = 10.0;
/// Half the height of the beer's surface, seen a little from above.
const SURFACE: f32 = 6.0;

/// A glass lower than this many points is the simple one, without
/// dimples and with strong walls.
pub const SMALL_BELOW: f32 = 64.0;

/// Colours of the indicator, from the design tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub line: Color32,
    pub glass: Color32,
    pub inside: Color32,
    pub handle: Color32,
    pub dimple: Color32,
    pub shine: Color32,
    pub shadow: Color32,
    /// The beer: its bright middle, its body, its sides.
    pub beer: [Color32; 3],
    /// The same when it has turned red.
    pub red: [Color32; 3],
    pub foam: Color32,
    pub foam_shade: Color32,
    pub ring: Color32,
    pub ring_track: Color32,
    pub ring_failed: Color32,
}

/// The size of the glass for a height, width over height as drawn.
pub struct Size;

impl Size {
    pub fn of_height(h: f32) -> egui::Vec2 {
        vec2(h * W / H, h)
    }
}

/// The pictures of one size.
#[derive(Clone)]
struct Layers {
    back: TextureHandle,
    front: TextureHandle,
    puff: TextureHandle,
}

/// The painter of the glass; it keeps the pictures of the sizes drawn.
#[derive(Default)]
pub struct Glass {
    look: Option<Look>,
    layers: HashMap<u32, Layers>,
}

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// One of our SVG files with the look's colours, `height` pixels high.
fn picture(svg: &str, look: &Look, height: u32) -> Option<egui::ColorImage> {
    let mut text = svg.to_string();
    // The longer name first: $foam is the start of $foam_shade.
    for (name, c) in [
        ("$line", look.line),
        ("$glass", look.glass),
        ("$inside", look.inside),
        ("$handle", look.handle),
        ("$dimple", look.dimple),
        ("$shine", look.shine),
        ("$shadow", look.shadow),
        ("$foam_shade", look.foam_shade),
        ("$foam", look.foam),
    ] {
        text = text.replace(name, &hex(c));
    }
    let tree = usvg::Tree::from_str(
        &text,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()?;
    let k = height as f32 / tree.size().height();
    let width = (tree.size().width() * k).ceil() as u32;
    let mut pm = tiny_skia::Pixmap::new(width.max(1), height.max(1))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(k, k),
        &mut pm.as_mut(),
    );
    Some(egui::ColorImage::from_rgba_premultiplied(
        [pm.width() as usize, pm.height() as usize],
        pm.data(),
    ))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// A fixed scatter of numbers in 0 to 1, the same on every frame.
fn scatter(i: usize, salt: f32) -> f32 {
    ((i as f32 * salt).sin() * 43_758.547).rem_euclid(1.0)
}

/// The bottom of the inside at `x`: flat with round corners.
fn floor_at(x: f32) -> f32 {
    let d = (x - LEFT).min(RIGHT - x).clamp(0.0, CORNER);
    BOTTOM - CORNER + (CORNER * CORNER - (CORNER - d).powi(2)).max(0.0).sqrt()
}

impl Glass {
    /// Paint the glass into `rect` (its shape from [`Size::of_height`])
    /// at `time` seconds; without `motion` nothing rises or sways.
    pub fn paint(
        &mut self,
        painter: &Painter,
        rect: Rect,
        s: &Shown,
        look: &Look,
        time: f64,
        motion: bool,
    ) {
        let small = rect.height() < SMALL_BELOW;
        let Some(layers) = self.layers(painter.ctx(), rect.height(), small, look) else {
            return;
        };
        let k = rect.height() / H;
        let at = |x: f32, y: f32| rect.min + vec2(x * k, y * k);
        let fade = |c: Color32| c.gamma_multiply(s.alpha);
        let whole = Rect::from_min_size(rect.min, vec2(W, H) * k);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let time = if motion { time as f32 } else { 0.0 };

        painter.image(layers.back.id(), whole, uv, fade(Color32::WHITE));

        let level = s.level.clamp(0.0, 1.0);
        let beer: [Color32; 3] = std::array::from_fn(|i| mix(look.beer[i], look.red[i], s.red));
        let top = BOTTOM - (BOTTOM - FULL) * level;
        let mid = (LEFT + RIGHT) / 2.0;
        let half = (RIGHT - LEFT) / 2.0;
        // The front edge of the surface hangs lower in the middle.
        let surface = |x: f32| {
            let u = ((x - mid) / half).clamp(-1.0, 1.0);
            SURFACE * (1.0 - u * u).sqrt()
        };

        if level > 0.004 {
            // The body: bright left of the middle, dark at the walls, and
            // deeper towards the bottom.
            let shade = |x: f32| {
                let u = (x - LEFT) / (RIGHT - LEFT);
                if u < 0.16 {
                    mix(beer[2], beer[1], u / 0.16)
                } else if u < 0.38 {
                    mix(beer[1], beer[0], (u - 0.16) / 0.22)
                } else if u < 0.68 {
                    mix(beer[0], beer[1], (u - 0.38) / 0.30)
                } else {
                    mix(beer[1], beer[2], (u - 0.68) / 0.32)
                }
            };
            let mut m = Mesh::default();
            let columns = if small { 16 } else { 40 };
            for i in 0..=columns {
                let x = LEFT + (RIGHT - LEFT) * i as f32 / columns as f32;
                let low = floor_at(x);
                let high = top.min(low);
                for (y, c) in [
                    (high, shade(x)),
                    ((high + low) / 2.0, shade(x)),
                    (low, mix(shade(x), beer[2], 0.55)),
                ] {
                    m.colored_vertex(at(x, y), fade(c));
                }
                if i > 0 {
                    let b = 3 * i as u32;
                    for r in 0..2 {
                        m.add_triangle(b - 3 + r, b + r, b - 2 + r);
                        m.add_triangle(b - 2 + r, b + r, b + 1 + r);
                    }
                }
            }
            painter.add(Shape::mesh(m));
            // A mesh has hard edges; a hairline smooths the round floor.
            let floor = (0..=columns).map(|i| {
                let x = LEFT + (RIGHT - LEFT) * i as f32 / columns as f32;
                at(x, floor_at(x))
            });
            let deep = mix(beer[1], beer[2], 0.7);
            painter.line(floor.collect(), Stroke::new(k.max(0.5), fade(deep)));

            // Bubbles rise, faster near the surface.
            let room = BOTTOM - 6.0 - top - SURFACE;
            if !small && room > 12.0 {
                for i in 0..26 {
                    let (a, b) = (scatter(i, 91.7), scatter(i, 37.3));
                    let p = (b + time * (0.16 + 0.2 * a)).fract();
                    let x =
                        LEFT + 8.0 + a * (2.0 * half - 16.0) + (time * 3.0 + i as f32).sin() * 1.6;
                    let y = BOTTOM - 6.0 - p * room;
                    let r = (1.5 + 1.6 * b * p) * k;
                    painter.circle(
                        at(x, y),
                        r,
                        fade(look.shine.gamma_multiply(0.34)),
                        Stroke::new(0.6 * k, fade(look.shine.gamma_multiply(0.75))),
                    );
                }
            }
        }

        // The foam: a band on the beer, over the rim when done.
        let foam = s.foam.clamp(0.0, 1.0) * smooth_in(level);
        let height = if small { 48.0 } else { 42.0 } * foam;
        let crest = top - height;
        // How far the foam stands over the rim.
        let over = ((foam - 0.75) / 0.25).clamp(0.0, 1.0) * ((level - 0.9) / 0.1).clamp(0.0, 1.0);
        if height > 1.0 {
            let mut m = Mesh::default();
            let columns = if small { 12 } else { 28 };
            for i in 0..=columns {
                let u = i as f32 / columns as f32;
                let x = LEFT + (RIGHT - LEFT) * u;
                let c = if u < 0.25 {
                    mix(look.foam_shade, look.foam, u / 0.25)
                } else if u < 0.6 {
                    look.foam
                } else {
                    mix(look.foam, look.foam_shade, (u - 0.6) / 0.4)
                };
                // Its upper edge lies behind the puffs, lower at the walls.
                let edge = crest + 5.0 + 5.0 * (2.0 * u - 1.0).powi(4);
                m.colored_vertex(at(x, if small { crest } else { edge.min(top) }), fade(c));
                let y = (top + surface(x)).min(floor_at(x));
                m.colored_vertex(at(x, y), fade(c));
                if i > 0 {
                    let b = 2 * i as u32;
                    m.add_triangle(b - 2, b, b - 1);
                    m.add_triangle(b - 1, b, b + 1);
                }
            }
            painter.add(Shape::mesh(m));
        }

        // Inside the glass the foam's puffs lie behind its front, the
        // crown before it.
        if over <= 0.0 {
            self.puffs(
                painter, &layers, &at, k, crest, foam, over, time, small, s.alpha,
            );
        }
        painter.image(layers.front.id(), whole, uv, fade(Color32::WHITE));
        if over > 0.0 {
            if !small {
                self.collar(painter, &at, crest, over, look, s.alpha);
            }
            self.puffs(
                painter, &layers, &at, k, crest, foam, over, time, small, s.alpha,
            );
        }
    }

    /// The foam that swells over the rim, with one drop running down.
    fn collar(
        &self,
        painter: &Painter,
        at: &dyn Fn(f32, f32) -> Pos2,
        crest: f32,
        over: f32,
        look: &Look,
        alpha: f32,
    ) {
        let out = 9.0 * over + 3.0;
        // Full at the rim already: the foam lies on the edge of the glass.
        let bulge = |a: f32| a.sin().max(0.0).sqrt();
        let mut points = Vec::new();
        for i in 0..=16 {
            let a = std::f32::consts::PI * i as f32 / 16.0;
            let y = RIM + 3.0 - (RIM + 3.0 - crest) * i as f32 / 16.0;
            points.push(at(LEFT - out * bulge(a), y));
        }
        for i in (0..=16).rev() {
            let a = std::f32::consts::PI * i as f32 / 16.0;
            let y = RIM + 3.0 - (RIM + 3.0 - crest) * i as f32 / 16.0;
            points.push(at(RIGHT + out * bulge(a), y));
        }
        let c = look.foam.gamma_multiply(alpha);
        // The outline is not convex: a fan from its middle fills it.
        let mut m = Mesh::default();
        m.colored_vertex(at((LEFT + RIGHT) / 2.0, (RIM + 3.0 + crest) / 2.0), c);
        for p in &points {
            m.colored_vertex(*p, c);
        }
        for i in 0..points.len() as u32 {
            m.add_triangle(0, i + 1, (i + 1) % points.len() as u32 + 1);
        }
        painter.add(Shape::mesh(m));
        // A mesh has hard edges; a hairline smooths them.
        points.push(points[0]);
        painter.line(points, Stroke::new(1.0, c));
        let run = 24.0 * over;
        // The drop tapers from the foam to its round end.
        let unit = (at(1.0, 0.0) - at(0.0, 0.0)).x;
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let w = 6.0 - 2.6 * (std::f32::consts::PI * t.min(0.8) / 0.8 / 2.0).sin()
                + 1.2 * ((t - 0.8) / 0.2).max(0.0);
            painter.circle_filled(at(LEFT - 5.0, RIM - 6.0 + run * t), w * unit, c);
        }
    }

    /// The round heads of the foam along its crest.
    #[allow(clippy::too_many_arguments)]
    fn puffs(
        &self,
        painter: &Painter,
        layers: &Layers,
        at: &dyn Fn(f32, f32) -> Pos2,
        k: f32,
        crest: f32,
        foam: f32,
        over: f32,
        time: f32,
        small: bool,
        alpha: f32,
    ) {
        if foam <= 0.02 {
            return;
        }
        let n = if small { 4 } else { 8 };
        let mid = (LEFT + RIGHT) / 2.0;
        let half = (RIGHT - LEFT) / 2.0;
        let out = 9.0 * over;
        for row in 0..if small || over <= 0.0 { 1 } else { 2 } {
            for i in 0..n {
                let u = if row == 0 {
                    (i as f32 + 0.5) / n as f32
                } else {
                    i as f32 / (n - 1) as f32
                };
                let x = LEFT - out + 8.0 + (2.0 * half + 2.0 * out - 16.0) * u;
                let dome = 1.0 - (2.0 * (x - mid) / (2.0 * half + 12.0)).powi(2);
                let r = if small {
                    17.0
                } else {
                    // Wide enough that each touches its neighbours.
                    2.0 * half / n as f32 * (0.7 + 0.16 * (i as f32 * 2.4 + row as f32).sin())
                } * (0.75 + 0.25 * foam)
                    * (0.75 + 0.25 * over);
                let sway = (time * 1.3 + (i + row * 3) as f32 * 1.9).sin() * 0.8;
                let y = crest + 3.0 - row as f32 * 7.0 * over - 9.0 * dome * over + sway;
                // A puff never reaches through the wall of the glass.
                let x = if over <= 0.0 {
                    x.clamp(LEFT + r, RIGHT - r)
                } else {
                    x
                };
                painter.image(
                    layers.puff.id(),
                    Rect::from_center_size(at(x, y), vec2(2.0, 2.0) * r * k),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE.gamma_multiply(alpha),
                );
            }
        }
    }

    /// The pictures for a glass of `points` height on this screen.
    fn layers(
        &mut self,
        ctx: &egui::Context,
        points: f32,
        small: bool,
        look: &Look,
    ) -> Option<Layers> {
        if self.look.as_ref() != Some(look) {
            self.look = Some(look.clone());
            self.layers.clear();
        }
        let height = (points * ctx.pixels_per_point()).round().max(8.0) as u32;
        if let Some(l) = self.layers.get(&height) {
            return Some(l.clone());
        }
        let (back, front) = if small {
            (
                include_str!("../../../assets/busy/small-back.svg"),
                include_str!("../../../assets/busy/small-front.svg"),
            )
        } else {
            (
                include_str!("../../../assets/busy/glass-back.svg"),
                include_str!("../../../assets/busy/glass-front.svg"),
            )
        };
        let load = |name: &str, svg: &str, h: u32| {
            picture(svg, look, h).map(|p| {
                ctx.load_texture(
                    format!("busy-{name}-{height}"),
                    p,
                    egui::TextureOptions::LINEAR,
                )
            })
        };
        let puff = include_str!("../../../assets/busy/puff.svg");
        let l = Layers {
            back: load("back", back, height)?,
            front: load("front", front, height)?,
            // The largest puff is a tenth of the glass high.
            puff: load("puff", puff, (height / 8).max(8))?,
        };
        // A few sizes are in use at once; a window moved between screens
        // must not keep every one it had.
        if self.layers.len() >= 6 {
            self.layers.clear();
        }
        self.layers.insert(height, l.clone());
        Some(l)
    }
}

/// An empty glass holds no foam: it comes with the first beer.
fn smooth_in(level: f32) -> f32 {
    (level / 0.06).clamp(0.0, 1.0)
}
