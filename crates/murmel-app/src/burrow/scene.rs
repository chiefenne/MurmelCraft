//! A very small 3D painter for the burrow: flat-shaded solids, sorted
//! back to front and drawn with egui. It needs no GPU pipeline of its own
//! and nothing of the mesh view, so an egg can never touch your model.

use egui::{Color32, Pos2, Rect, Shape, Stroke};
use glam::{DAffine3, DVec3};
use murmel_engine::Camera;

struct Face {
    layer: u8,
    depth: f64,
    look: Look,
}

enum Look {
    /// A filled polygon and the colour of its edges.
    Face(Vec<Pos2>, Color32, Option<Color32>),
    Shape(Shape),
    /// Laid out when it is painted.
    Text(Pos2, String, f32, Color32),
}

/// Mix `b` into `a`: `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A colour in more or less light (1 leaves it).
fn lit(c: Color32, f: f32) -> Color32 {
    let m = |x: u8| (f32::from(x) * f).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// One frame of solids seen by a camera in a part of the window.
pub struct Scene {
    faces: Vec<Face>,
    rect: Rect,
    camera: Camera,
    eye: DVec3,
    light: DVec3,
    project: Box<dyn Fn([f64; 3]) -> Option<[f64; 2]>>,
    /// What is drawn next lies over every lower layer.
    pub layer: u8,
    /// How bright a face is that the light does not reach (snow is
    /// brighter than fur).
    pub glow: f32,
}

impl Scene {
    /// `radius`: how far the scene reaches from the camera's target.
    pub fn new(rect: Rect, camera: Camera, radius: f64) -> Self {
        let aspect = aspect(rect);
        let project = Box::new(camera.projector(camera.target, radius, aspect));
        Self {
            faces: Vec::new(),
            rect,
            eye: camera.eye(),
            camera,
            light: DVec3::new(-0.45, -0.55, 0.75).normalize(),
            project,
            layer: 0,
            glow: 0.62,
        }
    }

    /// Where a point stands in the window.
    pub fn at(&self, p: DVec3) -> Option<Pos2> {
        let [x, y] = (self.project)(p.into())?;
        Some(egui::pos2(
            self.rect.center().x + (x * 0.5) as f32 * self.rect.width(),
            self.rect.center().y - (y * 0.5) as f32 * self.rect.height(),
        ))
    }

    /// The point of the plane z = `z` under a place in the window.
    pub fn on_plane(&self, pos: Pos2, z: f64) -> Option<DVec3> {
        let v = pos - self.rect.center();
        let ndc = [
            f64::from(v.x / self.rect.width().max(1.0)) * 2.0,
            f64::from(-v.y / self.rect.height().max(1.0)) * 2.0,
        ];
        let (from, dir) = self.camera.ray(ndc, aspect(self.rect));
        let t = (z - from.z) / dir.z;
        (t.is_finite() && t > 0.0).then(|| from + dir * t)
    }

    /// A flat face, seen from the side its corners run counter-clockwise;
    /// `line` is the colour of its edges.
    pub fn face(&mut self, pts: &[DVec3], c: Color32, line: Option<Color32>) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        let mid = pts.iter().sum::<DVec3>() / n as f64;
        let normal = (0..n)
            .map(|i| (pts[i] - mid).cross(pts[(i + 1) % n] - mid))
            .sum::<DVec3>()
            .normalize_or_zero();
        if normal.dot(self.eye - mid) <= 0.0 {
            return;
        }
        let Some(at) = pts.iter().map(|&p| self.at(p)).collect::<Option<Vec<_>>>() else {
            return;
        };
        let fill = lit(
            c,
            self.glow + (1.04 - self.glow) * normal.dot(self.light).max(0.0) as f32,
        );
        self.faces.push(Face {
            layer: self.layer,
            depth: (self.eye - mid).length(),
            look: Look::Face(at, fill, line),
        });
    }

    /// The side and end faces of a body whose bottom and top outlines
    /// have the same number of corners (counter-clockwise from above).
    pub fn loft(&mut self, bottom: &[DVec3], top: &[DVec3], c: Color32, line: Option<Color32>) {
        let n = bottom.len().min(top.len());
        for i in 0..n {
            let j = (i + 1) % n;
            self.face(&[bottom[i], bottom[j], top[j], top[i]], c, line);
        }
        self.face(&top[..n], c, line);
        let under: Vec<DVec3> = bottom[..n].iter().rev().copied().collect();
        self.face(&under, c, line);
    }

    pub fn block(
        &mut self,
        tf: DAffine3,
        min: [f64; 3],
        max: [f64; 3],
        c: Color32,
        line: Option<Color32>,
    ) {
        let ring = |z: f64| {
            [
                (min[0], min[1]),
                (max[0], min[1]),
                (max[0], max[1]),
                (min[0], max[1]),
            ]
            .map(|(x, y)| tf.transform_point3(DVec3::new(x, y, z)))
        };
        self.loft(&ring(min[2]), &ring(max[2]), c, line);
    }

    /// An ellipsoid with half axes `r` along the axes of `tf`.
    pub fn ball(&mut self, tf: DAffine3, mid: [f64; 3], r: [f64; 3], c: Color32, fine: usize) {
        let (nu, nv) = (fine * 2, fine);
        let p = |i: usize, j: usize| {
            let u = i as f64 / nu as f64 * std::f64::consts::TAU;
            let v = j as f64 / nv as f64 * std::f64::consts::PI;
            tf.transform_point3(DVec3::new(
                mid[0] + r[0] * v.sin() * u.cos(),
                mid[1] + r[1] * v.sin() * u.sin(),
                mid[2] - r[2] * v.cos(),
            ))
        };
        for i in 0..nu {
            for j in 0..nv {
                let (a, b) = (p(i, j), p(i + 1, j));
                let (d, e) = (p(i, j + 1), p(i + 1, j + 1));
                if j == 0 {
                    self.face(&[a, e, d], c, None);
                } else if j + 1 == nv {
                    self.face(&[a, b, d], c, None);
                } else {
                    self.face(&[a, b, e, d], c, None);
                }
            }
        }
    }

    /// A round bar from `a` to `b`, `ra` and `rb` thick at its ends.
    pub fn bar(&mut self, tf: DAffine3, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, c: Color32) {
        let (a, b) = (DVec3::from(a), DVec3::from(b));
        let dir = (b - a).normalize_or(DVec3::Z);
        let side = dir.any_orthonormal_vector();
        let up = dir.cross(side);
        let ring = |m: DVec3, r: f64| {
            (0..10)
                .map(|k| {
                    let (s, c) = (f64::from(k) / 10.0 * std::f64::consts::TAU).sin_cos();
                    tf.transform_point3(m + side * (r * c) + up * (r * s))
                })
                .collect::<Vec<_>>()
        };
        self.loft(&ring(a, ra), &ring(b, rb), c, None);
    }

    /// Something flat over the scene (a ring, a line) at the depth of `p`.
    pub fn mark(&mut self, p: DVec3, shape: Shape) {
        self.faces.push(Face {
            layer: self.layer,
            depth: (self.eye - p).length(),
            look: Look::Shape(shape),
        });
    }

    /// Text facing the window, centred on `p`.
    pub fn text(&mut self, p: DVec3, text: String, size: f32, c: Color32) {
        if let Some(at) = self.at(p) {
            self.faces.push(Face {
                layer: self.layer,
                depth: (self.eye - p).length(),
                look: Look::Text(at, text, size, c),
            });
        }
    }

    /// Draw it: lower layers first, in each the farthest face first.
    pub fn paint(mut self, painter: &egui::Painter) {
        self.faces
            .sort_by(|a, b| a.layer.cmp(&b.layer).then(b.depth.total_cmp(&a.depth)));
        // plain triangles share their edges exactly, so no seam shows
        // between neighbours, and thin faces throw no spikes as the
        // mitred outline of a polygon does
        let mut fill = egui::Mesh::default();
        for f in self.faces {
            match f.look {
                Look::Face(at, c, line) => {
                    let first = fill.vertices.len() as u32;
                    for &p in &at {
                        fill.colored_vertex(p, c);
                    }
                    for k in 2..at.len() as u32 {
                        fill.add_triangle(first, first + k - 1, first + k);
                    }
                    if let Some(l) = line {
                        painter.add(std::mem::take(&mut fill));
                        for k in 0..at.len() {
                            let ends = [at[k], at[(k + 1) % at.len()]];
                            painter.line_segment(ends, Stroke::new(1.0, l));
                        }
                    }
                }
                Look::Shape(s) => {
                    painter.add(std::mem::take(&mut fill));
                    painter.add(s);
                }
                Look::Text(at, text, size, c) => {
                    painter.add(std::mem::take(&mut fill));
                    painter.text(
                        at,
                        egui::Align2::CENTER_CENTER,
                        text,
                        egui::FontId::proportional(size),
                        c,
                    );
                }
            }
        }
        painter.add(fill);
    }
}

pub fn aspect(rect: Rect) -> f64 {
    f64::from(rect.width().max(1.0) / rect.height().max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the place a point is drawn at leads back to the point,
    /// so a click means the cell that is seen under it, and a face turned
    /// away is not drawn. Breaks if the projection and the ray of a click
    /// disagreed (every shot would miss by a cell or more).
    #[test]
    fn a_click_hits_what_is_drawn() {
        let cam = Camera {
            pitch_deg: 50.0,
            yaw_deg: -80.0,
            distance: 30.0,
            ..Camera::default()
        };
        let rect = Rect::from_min_size(egui::pos2(260.0, 76.0), egui::vec2(1100.0, 700.0));
        let mut s = Scene::new(rect, cam, 20.0);
        for p in [[0.0, 0.0], [7.5, -4.5], [-11.0, 3.0]] {
            let p = DVec3::new(p[0], p[1], 0.05);
            let back = s.on_plane(s.at(p).unwrap(), 0.05).unwrap();
            assert!((back - p).length() < 1e-3, "{p} came back as {back}");
        }
        let top = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y];
        s.face(&top, Color32::WHITE, None);
        assert_eq!(s.faces.len(), 1);
        let under: Vec<DVec3> = top.iter().rev().copied().collect();
        s.face(&under, Color32::WHITE, None);
        assert_eq!(s.faces.len(), 1, "the underside is hidden");
    }
}
