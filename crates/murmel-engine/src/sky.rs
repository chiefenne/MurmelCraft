//! A sky of your own: a panorama in a Radiance picture file (`.hdr`) as
//! the light round the model ([`crate::look::Environment::Sky`]; plan
//! LQ-10, docs/ray-tracing.md).
//!
//! - The file is Ward's ("Real pixels", Graphics Gems II, 1991): four
//!   bytes a pixel, three colours and the exponent they share, its rows
//!   packed by runs. Twice as wide as high, it holds every direction:
//!   the middle of the picture lies ahead, its top edge is up.
//! - Files come in any brightness, so a sky is brought to the mean
//!   light of the built-in ones ([`MEAN`]); what lies between the light
//!   and the dark in it stays.
//! - The live picture takes the light in three parts. Matte surfaces
//!   take the sky's light from nine numbers a colour (Ramamoorthi and
//!   Hanrahan 2001, "An efficient representation for irradiance
//!   environment maps"); glossy ones from copies of it blurred as each
//!   roughness blurs it, every texel the mean over facets spread evenly
//!   (Karis 2013, the split sum). A small bright sun is taken out of
//!   both and is a light of its own, which casts the shadows.
//! - The ray-traced picture sends rays to the sky's texels as often as
//!   their light is strong, by the running sums of their weights, rows
//!   first and then along the row (Pharr and Humphreys 2004, "Infinite
//!   area light source with importance sampling"); `cells` holds them.

use std::path::{Path, PathBuf};

use murmel_mesh::MeshError;
use murmel_mesh::par;

/// The mean light of a sky over all directions, as of the built-in
/// outdoors and studio.
pub const MEAN: f32 = 0.55;

/// The widest picture kept for what mirrors and what shows behind the
/// model, and the widest the ray-traced picture sends rays to.
const SHARP: usize = 4096;
const TRACED: usize = 2048;

/// The widest file read.
const MAX_SIDE: usize = 32768;

/// The blurred copies: the first's width, each next half of it, for the
/// roughnesses 1/6, 2/6, ... 1.
pub const SOFT: usize = 512;
pub const LEVELS: usize = 6;

/// The half size of the sun as a light of its own, radians (as the
/// outdoors' in look.wgsl).
pub const SUN_HALF: f32 = 0.03;

/// The least share of the sky's light that makes a small bright spot
/// its sun.
const SUN_SHARE: f64 = 0.05;

/// One blurred copy.
#[derive(Clone, Debug)]
pub struct Level {
    pub size: [usize; 2],
    pub texels: Vec<[f32; 3]>,
}

/// A sky read from a file.
#[derive(Clone, Debug)]
pub struct Sky {
    pub path: PathBuf,
    /// The file's width and height.
    pub size: [usize; 2],
    /// Which content it is: two skies with one number are the same.
    pub id: u64,
    /// The picture for mirrors and the background, colours with a shared
    /// exponent (`Rgb9e5Ufloat`).
    pub sharp_size: [usize; 2],
    pub sharp: Vec<u32>,
    pub soft: Vec<Level>,
    /// The light a white matte surface takes from the sky without its
    /// sun, for its normal (x, y, z): the factors of 1, y, z, x, xy, yz,
    /// 3zz - 1, xz, xx - yy.
    pub matte: [[f32; 3]; 9],
    /// The brightest spot: degrees round the up axis and above the
    /// horizon, as [`crate::look::Shadows`] counts them.
    pub azimuth: f32,
    pub elevation: f32,
    /// The sun's radiance over its box of [`SUN_HALF`], if the sky has
    /// a sun.
    pub sun: Option<[f32; 3]>,
    /// For the ray-traced picture, row by row: a vector whose x is the
    /// running sum of the rows' weights up to this one, then the row's
    /// texels, w the running sum along it. One more than the picture is
    /// wide, and its height.
    pub cells: Vec<[f32; 4]>,
    pub cells_size: [usize; 2],
}

impl PartialEq for Sky {
    fn eq(&self, other: &Sky) -> bool {
        self.id == other.id && self.path == other.path
    }
}

fn bad(path: &Path, what: impl std::fmt::Display) -> MeshError {
    MeshError::new("SKY001", format!("{}: {what}", path.display()))
}

fn bright(c: [f32; 3]) -> f64 {
    0.2126 * f64::from(c[0]) + 0.7152 * f64::from(c[1]) + 0.0722 * f64::from(c[2])
}

/// The colour of a pixel of a Radiance file.
fn light(p: [u8; 4]) -> [f32; 3] {
    if p[3] == 0 {
        return [0.0; 3];
    }
    let k = (i32::from(p[3]) - 136) as f32;
    [p[0], p[1], p[2]].map(|c| (f32::from(c) + 0.5) * k.exp2())
}

/// A file's size, its pixels (colours and their shared exponent) and
/// whether the colours are X, Y and Z.
type Pixels = ([usize; 2], Vec<[u8; 4]>, bool);

/// The pixels of a Radiance file with their width and height.
fn pixels(bytes: &[u8]) -> Result<Pixels, String> {
    let mut at = 0;
    let mut line = || -> Option<&str> {
        let rest = bytes.get(at..)?;
        let n = rest.iter().take(4096).position(|&b| b == b'\n')?;
        at += n + 1;
        std::str::from_utf8(&rest[..n]).ok().map(str::trim_end)
    };
    let first = line().unwrap_or_default();
    if !first.starts_with("#?") {
        return Err("no Radiance picture (.hdr): it does not begin with #?".into());
    }
    let mut xyz = false;
    loop {
        let l = line().ok_or("its head has no end")?;
        if l.is_empty() {
            break;
        }
        if let Some(f) = l.strip_prefix("FORMAT=") {
            xyz = match f.trim() {
                "32-bit_rle_rgbe" => false,
                "32-bit_rle_xyze" => true,
                other => return Err(format!("the pixel format {other} is not read")),
            };
        }
    }
    let size = line().ok_or("it has no size")?;
    let words: Vec<&str> = size.split_whitespace().collect();
    let (h, w) = match words.as_slice() {
        ["-Y", h, "+X", w] => (h.parse::<usize>(), w.parse::<usize>()),
        _ => return Err(format!("its rows do not run from the top left: {size}")),
    };
    let (Ok(h), Ok(w)) = (h, w) else {
        return Err(format!("no size: {size}"));
    };
    if w < 8 || h < 4 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("{w} x {h} pixels; 8 x 4 to {MAX_SIDE} are read"));
    }
    if w.abs_diff(2 * h) > w / 50 {
        return Err(format!(
            "{w} x {h} pixels; a panorama of all directions is twice as wide as high"
        ));
    }
    let short = || "the file ends before its last row".to_string();
    // (a row takes at least four bytes a run of 127 or 255 pixels)
    if (bytes.len() - at) < h * (w / 64) {
        return Err(short());
    }
    let mut out: Vec<[u8; 4]> = Vec::with_capacity(w * h);
    let mut next = |n: usize| -> Result<&[u8], String> {
        let got = bytes.get(at..at + n).ok_or_else(short)?;
        at += n;
        Ok(got)
    };
    let mut row = vec![[0u8; 4]; w];
    for _ in 0..h {
        let head: [u8; 4] = next(4)?.try_into().map_err(|_| short())?;
        let packed = usize::from(head[2]) << 8 | usize::from(head[3]);
        if head[0] == 2 && head[1] == 2 && packed == w && w < 32768 {
            for k in 0..4 {
                let mut x = 0;
                while x < w {
                    let n = usize::from(next(1)?[0]);
                    let (n, run) = if n > 128 { (n - 128, true) } else { (n, false) };
                    if n == 0 || x + n > w {
                        return Err("a row is longer than the picture is wide".into());
                    }
                    if run {
                        let v = next(1)?[0];
                        row[x..x + n].iter_mut().for_each(|p| p[k] = v);
                    } else {
                        let v = next(n)?;
                        row[x..x + n].iter_mut().zip(v).for_each(|(p, v)| p[k] = *v);
                    }
                    x += n;
                }
            }
        } else {
            // single pixels, a run written as 1 1 1 and its length
            let (mut x, mut p, mut shift) = (0, head, 0);
            loop {
                if p[..3] == [1, 1, 1] {
                    let n = usize::from(p[3]) << shift;
                    if x == 0 || x + n > w {
                        return Err("a row is longer than the picture is wide".into());
                    }
                    let last = row[x - 1];
                    row[x..x + n].fill(last);
                    x += n;
                    shift = (shift + 8).min(16);
                } else {
                    row[x] = p;
                    x += 1;
                    shift = 0;
                }
                if x >= w {
                    break;
                }
                p = next(4)?.try_into().map_err(|_| short())?;
            }
        }
        out.extend_from_slice(&row);
    }
    Ok(([w, h], out, xyz))
}

/// `from` made `to` wide and high, each texel the mean of those under it.
fn smaller(from: &[[f32; 3]], size: [usize; 2], to: [usize; 2]) -> Vec<[f32; 3]> {
    let span = |k: usize, n: usize, m: usize| {
        let a = k * n / m;
        a..((k + 1) * n / m).max(a + 1)
    };
    par::collect(to[0] * to[1], 1 << 14, |r| {
        r.map(|i| {
            let mut sum = [0.0f64; 3];
            let mut n = 0.0;
            for y in span(i / to[0], size[1], to[1]) {
                for x in span(i % to[0], size[0], to[0]) {
                    let c = from[y * size[0] + x];
                    (0..3).for_each(|k| sum[k] += f64::from(c[k]));
                    n += 1.0;
                }
            }
            sum.map(|s| (s / n) as f32)
        })
        .collect()
    })
}

/// The size of a sky at most `w` wide.
fn fit(size: [usize; 2], w: usize) -> [usize; 2] {
    if size[0] <= w { size } else { [w, w / 2] }
}

/// The direction of the texel (x, y) of a sky of `size`: x right, y up,
/// the middle of the picture at -z.
fn way(x: f64, y: f64, size: [usize; 2]) -> [f64; 3] {
    let a = (x + 0.5) / size[0] as f64 * std::f64::consts::TAU - std::f64::consts::PI;
    let t = (y + 0.5) / size[1] as f64 * std::f64::consts::PI;
    [t.sin() * a.sin(), t.cos(), -t.sin() * a.cos()]
}

/// The solid angle of a texel in row `y`.
fn solid(y: usize, size: [usize; 2]) -> f64 {
    let t = |y: usize| (y as f64 / size[1] as f64 * std::f64::consts::PI).cos();
    (t(y) - t(y + 1)) * std::f64::consts::TAU / size[0] as f64
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The sky's light along `d`, mixed between the texels.
fn seen(t: &[[f32; 3]], size: [usize; 2], d: [f64; 3]) -> [f32; 3] {
    let u = (d[0].atan2(-d[2]) / std::f64::consts::TAU + 0.5) * size[0] as f64 - 0.5;
    let v = d[1].clamp(-1.0, 1.0).acos() / std::f64::consts::PI * size[1] as f64 - 0.5;
    let (x, y) = (u.floor(), v.floor());
    let (fx, fy) = ((u - x) as f32, (v - y) as f32);
    let at = |x: f64, y: f64| {
        let x = (x as i64).rem_euclid(size[0] as i64) as usize;
        let y = (y as i64).clamp(0, size[1] as i64 - 1) as usize;
        t[y * size[0] + x]
    };
    let [a, b, c, e] = [
        at(x, y),
        at(x + 1.0, y),
        at(x, y + 1.0),
        at(x + 1.0, y + 1.0),
    ];
    std::array::from_fn(|k| {
        (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + e[k] * fx) * fy
    })
}

/// Three colours with one exponent in 32 bits (nine bits a colour, five
/// of the exponent, as the OpenGL extension EXT_texture_shared_exponent
/// lays them out).
fn shared(c: [f32; 3]) -> u32 {
    let c = c.map(|x| if x > 0.0 { x.min(65408.0) } else { 0.0 });
    let most = c[0].max(c[1]).max(c[2]);
    if most < 1e-9 {
        return 0;
    }
    let mut e = (most.log2().floor() as i32).max(-16) + 16;
    let step = |e: i32| ((e - 24) as f32).exp2();
    if (most / step(e)).round() >= 512.0 {
        e += 1;
    }
    let q = |x: f32| ((x / step(e)).round() as u32).min(511);
    q(c[0]) | q(c[1]) << 9 | q(c[2]) << 18 | (e as u32) << 27
}

/// The sky as facets of roughness `rough` blur it, seen straight on.
fn blurred(from: &[[f32; 3]], size: [usize; 2], to: [usize; 2], rough: f64) -> Vec<[f32; 3]> {
    const TURNS: usize = 24;
    const RINGS: usize = 12;
    let a2 = rough.powi(4);
    // the directions mirrored by facets spread evenly, and their weights
    let ways: Vec<([f64; 3], f64)> = (0..RINGS * TURNS)
        .filter_map(|i| {
            let u = ((i / TURNS) as f64 + 0.5) / RINGS as f64;
            let w = ((i % TURNS) as f64 + 0.5 * ((i / TURNS) % 2) as f64) / TURNS as f64
                * std::f64::consts::TAU;
            let c = ((1.0 - u) / (1.0 + (a2 - 1.0) * u)).sqrt();
            let s = (1.0 - c * c).max(0.0).sqrt();
            let l = [
                2.0 * c * s * w.cos(),
                2.0 * c * s * w.sin(),
                2.0 * c * c - 1.0,
            ];
            (l[2] > 0.0).then_some((l, l[2]))
        })
        .collect();
    let all: f64 = ways.iter().map(|w| w.1).sum();
    par::collect(to[0] * to[1], 64, |r| {
        r.map(|i| {
            let n = way((i % to[0]) as f64, (i / to[0]) as f64, to);
            // level, and across both
            let long = (n[0] * n[0] + n[2] * n[2]).sqrt().max(1e-9);
            let x = [-n[2] / long, 0.0, n[0] / long];
            let y = [
                n[1] * x[2] - n[2] * x[1],
                n[2] * x[0] - n[0] * x[2],
                n[0] * x[1] - n[1] * x[0],
            ];
            let mut sum = [0.0f64; 3];
            for (l, w) in &ways {
                let d = std::array::from_fn(|k| x[k] * l[0] + y[k] * l[1] + n[k] * l[2]);
                let c = seen(from, size, d);
                (0..3).for_each(|k| sum[k] += w * f64::from(c[k]));
            }
            sum.map(|s| (s / all) as f32)
        })
        .collect()
    })
}

/// The nine numbers a colour of the light a matte surface takes.
fn matte(t: &[[f32; 3]], size: [usize; 2]) -> [[f32; 3]; 9] {
    use std::f64::consts::PI;
    // the squares of the harmonics' factors times how the cosine
    // weakens each band (pi, 2 pi / 3, pi / 4), over pi
    let band = [
        0.25 / PI,
        0.75 / PI * 2.0 / 3.0,
        0.75 / PI * 2.0 / 3.0,
        0.75 / PI * 2.0 / 3.0,
        3.75 / PI * 0.25,
        3.75 / PI * 0.25,
        0.3125 / PI * 0.25,
        3.75 / PI * 0.25,
        0.9375 / PI * 0.25,
    ];
    let mut out = [[0.0f64; 3]; 9];
    for (i, c) in t.iter().enumerate() {
        let d = way((i % size[0]) as f64, (i / size[0]) as f64, size);
        let w = solid(i / size[0], size);
        for (k, b) in basis(d).into_iter().enumerate() {
            (0..3).for_each(|j| out[k][j] += w * band[k] * b * f64::from(c[j]));
        }
    }
    out.map(|c| c.map(|x| x as f32))
}

fn basis([x, y, z]: [f64; 3]) -> [f64; 9] {
    [
        1.0,
        y,
        z,
        x,
        x * y,
        y * z,
        3.0 * z * z - 1.0,
        x * z,
        x * x - y * y,
    ]
}

/// The brightest spot of a sky, and the light of its sun if it has one,
/// which is then taken out of `t`.
fn sun(t: &mut [[f32; 3]], size: [usize; 2]) -> ([f64; 3], Option<[f32; 3]>) {
    let dir = |i: usize| way((i % size[0]) as f64, (i / size[0]) as f64, size);
    let top = t
        .iter()
        .enumerate()
        .map(|(i, c)| (i, bright(*c)))
        .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
    // the middle of what is half as bright near it
    let peak = dir(top.0);
    let near = |deg: f64| deg.to_radians().cos();
    let mut mid = [0.0f64; 3];
    for (i, c) in t.iter().enumerate() {
        let d = dir(i);
        if dot(d, peak) > near(4.0) && bright(*c) >= 0.5 * top.1 {
            let w = bright(*c) * solid(i / size[0], size);
            (0..3).for_each(|k| mid[k] += w * d[k]);
        }
    }
    let long = dot(mid, mid).sqrt();
    let at = if long > 0.0 {
        mid.map(|x| x / long)
    } else {
        peak
    };
    // the sky round it, which stays
    let (mut round, mut n) = ([0.0f64; 3], 0.0);
    let mut all = 0.0;
    for (i, c) in t.iter().enumerate() {
        let (w, c1) = (solid(i / size[0], size), dot(dir(i), at));
        all += w * bright(*c);
        if c1 < near(8.0) && c1 > near(12.0) {
            (0..3).for_each(|k| round[k] += w * f64::from(c[k]));
            n += w;
        }
    }
    let round = round.map(|x| (x / n.max(1e-30)) as f32);
    let over = |c: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| (c[k] - round[k]).max(0.0)) };
    let (mut core, mut whole) = (0.0, [0.0f64; 3]);
    for (i, c) in t.iter().enumerate() {
        let c1 = dot(dir(i), at);
        if c1 > near(6.0) {
            let (w, o) = (solid(i / size[0], size), over(*c));
            (0..3).for_each(|k| whole[k] += w * f64::from(o[k]));
            if c1 > near(3.0) {
                core += w * bright(o);
            }
        }
    }
    let sum = bright(whole.map(|x| x as f32));
    if sum < SUN_SHARE * all || core < 0.7 * sum || at[1] <= 0.0 {
        return (at, None);
    }
    for (i, c) in t.iter_mut().enumerate() {
        if dot(way((i % size[0]) as f64, (i / size[0]) as f64, size), at) > near(6.0) {
            *c = std::array::from_fn(|k| c[k].min(round[k]));
        }
    }
    let box_ = 4.0 * f64::from(SUN_HALF).powi(2);
    (at, Some(whole.map(|x| (x / box_) as f32)))
}

/// What the ray-traced picture picks its rays by ([`Sky::cells`]).
fn cells(t: &[[f32; 3]], size: [usize; 2]) -> Vec<[f32; 4]> {
    let [w, h] = size;
    let mean = t.iter().map(|c| bright(*c)).sum::<f64>() / t.len().max(1) as f64;
    // A texel counts for the brightest next to it, as the light is
    // mixed between texels, and never for nothing.
    let rows = par::collect(h, 16, |r| {
        r.map(|y| {
            let mut sum = 0.0;
            let sums: Vec<f64> = (0..w)
                .map(|x| {
                    let mut most = 1e-3 * mean.max(1e-12);
                    for v in y.saturating_sub(1)..(y + 2).min(h) {
                        for u in [(x + w - 1) % w, x, (x + 1) % w] {
                            most = bright(t[v * w + u]).max(most);
                        }
                    }
                    sum += most;
                    sum
                })
                .collect();
            (sums, sum)
        })
        .collect()
    });
    let weight = |y: usize| rows[y].1 * solid(y, size);
    let all: f64 = (0..h).map(weight).sum();
    let mut out = Vec::with_capacity((w + 1) * h);
    let mut sum = 0.0;
    for (y, (sums, row)) in rows.iter().enumerate() {
        sum += weight(y);
        out.push([(sum / all) as f32, 0.0, 0.0, 0.0]);
        for (x, s) in sums.iter().enumerate() {
            let [r, g, b] = t[y * w + x];
            out.push([r, g, b, (s / row) as f32]);
        }
    }
    out
}

impl Sky {
    /// Read the panorama at `path`.
    pub fn read(path: &Path) -> Result<Sky, MeshError> {
        let bytes = std::fs::read(path).map_err(|e| bad(path, e))?;
        Sky::parse(path, &bytes)
    }

    fn parse(path: &Path, bytes: &[u8]) -> Result<Sky, MeshError> {
        let (size, raw, xyz) = pixels(bytes).map_err(|e| bad(path, e))?;
        let id = murmel_mesh::hash::FileHash::Blake3.of_bytes(bytes);
        let id = id
            .get(..16)
            .and_then(|d| u64::from_str_radix(d, 16).ok())
            .unwrap_or(0);
        let mut all: Vec<[f32; 3]> = par::collect(raw.len(), 1 << 14, |r| {
            r.map(|i| {
                let c = light(raw[i]);
                if !xyz {
                    return c;
                }
                // CIE 1931 to the screen's primaries (IEC 61966-2-1)
                let [x, y, z] = c;
                [
                    3.2406 * x - 1.5372 * y - 0.4986 * z,
                    -0.9689 * x + 1.8758 * y + 0.0415 * z,
                    0.0557 * x - 0.2040 * y + 1.0570 * z,
                ]
                .map(|v| v.max(0.0))
            })
            .collect()
        });
        drop(raw);
        let mean = all
            .iter()
            .enumerate()
            .map(|(i, c)| solid(i / size[0], size) * bright(*c))
            .sum::<f64>()
            / (4.0 * std::f64::consts::PI);
        if !(mean.is_finite() && mean > 0.0) {
            return Err(bad(path, "the picture is black"));
        }
        let scale = (f64::from(MEAN) / mean) as f32;
        par::chunks_mut(&mut all, 1 << 14, |_, t| {
            t.iter_mut().for_each(|c| *c = c.map(|x| x * scale));
        });
        let sharp_size = fit(size, SHARP);
        if sharp_size != size {
            all = smaller(&all, size, sharp_size);
        }
        let sharp = par::collect(all.len(), 1 << 14, |r| r.map(|i| shared(all[i])).collect());
        let traced = fit(sharp_size, TRACED);
        if traced != sharp_size {
            all = smaller(&all, sharp_size, traced);
        }
        let cells = cells(&all, traced);
        let (at, sun) = sun(&mut all, traced);
        let soft = (0..LEVELS)
            .map(|k| {
                let to = [SOFT >> k, SOFT >> (k + 1)];
                let from = fit(traced, to[0]);
                let rough = (k + 1) as f64 / LEVELS as f64;
                Level {
                    size: to,
                    texels: blurred(&smaller(&all, traced, from), from, to, rough),
                }
            })
            .collect();
        // (nine numbers need no more than this)
        let low = fit(traced, 128);
        let matte = matte(&smaller(&all, traced, low), low);
        Ok(Sky {
            path: path.to_path_buf(),
            size,
            id,
            sharp_size,
            sharp,
            matte,
            soft,
            azimuth: at[0].atan2(at[2]).to_degrees() as f32,
            elevation: at[1].clamp(-1.0, 1.0).asin().to_degrees() as f32,
            sun,
            cells,
            cells_size: [traced[0] + 1, traced[1]],
        })
    }

    /// How far the sky is turned round the up axis so that its brightest
    /// spot lies at `azimuth` (degrees): the cosine and the sine.
    pub fn turned(&self, azimuth: f32) -> [f32; 2] {
        let t = (azimuth - self.azimuth).to_radians();
        [t.cos(), t.sin()]
    }

    /// The direction of its brightest spot in the lights' frame, turned
    /// to `azimuth`.
    pub fn sun_dir(&self, azimuth: f32) -> [f32; 3] {
        let (a, e) = (azimuth.to_radians(), self.elevation.to_radians());
        [a.sin() * e.cos(), e.sin(), a.cos() * e.cos()]
    }
}

/// Write a panorama of `size` as a Radiance picture, its pixels
/// unpacked.
pub fn write(path: &Path, size: [usize; 2], texels: &[[f32; 3]]) -> std::io::Result<()> {
    let [w, h] = size;
    let mut out = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes();
    for c in texels {
        let most = c[0].max(c[1]).max(c[2]);
        if most < 1e-32 {
            out.extend([0; 4]);
            continue;
        }
        let e = most.log2().floor() as i32 + 1;
        let k = ((8 - e) as f32).exp2();
        out.extend(c.map(|x| (x.max(0.0) * k) as u8));
        out.push((e + 128) as u8);
    }
    std::fs::write(path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky(size: [usize; 2], f: impl Fn([f64; 3]) -> [f32; 3]) -> Sky {
        let t: Vec<[f32; 3]> = (0..size[0] * size[1])
            .map(|i| f(way((i % size[0]) as f64, (i / size[0]) as f64, size)))
            .collect();
        let dir = std::env::temp_dir().join(format!("murmel-sky-{}-{size:?}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sky.hdr");
        write(&path, size, &t).unwrap();
        let s = Sky::read(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        s
    }

    /// Invariant: every way a Radiance file can pack a row gives the
    /// same pixels, and a file that is none, is cut short, black or no
    /// whole panorama is refused with its reason. Breaks when a run is
    /// counted wrongly or a length is trusted; the pictures' tests only
    /// read unpacked files.
    #[test]
    fn rows_are_read_however_they_are_packed() {
        let head = |w: usize| {
            format!(
                "#?RGBE\nEXPOSURE=2\nFORMAT=32-bit_rle_rgbe\n\n-Y {} +X {w}\n",
                w / 2
            )
        };
        let (a, b) = ([10u8, 20, 30, 130], [200u8, 100, 50, 129]);
        let mut plain = head(8).into_bytes();
        let mut old = plain.clone();
        let mut new = plain.clone();
        for _ in 0..4 {
            (0..5).for_each(|_| plain.extend(a));
            (0..3).for_each(|_| plain.extend(b));
            old.extend(a);
            old.extend([1, 1, 1, 4]);
            old.extend(b);
            old.extend([1, 1, 1, 2]);
            new.extend([2, 2, 0, 8]);
            for k in 0..4 {
                new.extend([128 + 5, a[k], 3, b[k], b[k], b[k]]);
            }
        }
        let want = pixels(&plain).unwrap();
        assert_eq!(want.1[4], a);
        assert_eq!(want.1[5], b);
        assert_eq!(pixels(&old).unwrap(), want);
        assert_eq!(pixels(&new).unwrap(), want);
        assert_eq!(light([128, 0, 0, 129])[0], 128.5 / 128.0);
        for (bytes, why) in [
            (b"BM".to_vec(), "#?"),
            (plain[..plain.len() - 3].to_vec(), "ends before"),
            (new[..new.len() - 9].to_vec(), "ends before"),
            (
                [head(8).as_bytes(), &[2, 2, 0, 8, 255, 1]].concat(),
                "longer",
            ),
            ([head(8).as_bytes(), &[1, 1, 1, 9]].concat(), "longer"),
            (b"#?R\n\n-Y 8 +X 8\n".to_vec(), "twice as wide"),
            (b"#?R\n\n-Y 9999999 +X 8\n".to_vec(), "are read"),
            (b"#?R\nFORMAT=16\n\n-Y 4 +X 8\n".to_vec(), "format"),
        ] {
            let e = pixels(&bytes).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let black = [head(8).as_bytes(), &[0; 128]].concat();
        let e = Sky::parse(Path::new("x.hdr"), &black).unwrap_err();
        assert_eq!(e.code, "SKY001");
    }

    /// Invariant: whatever the file's brightness, the parts the live
    /// picture takes a sky's light in give the light the sky sends: an
    /// even sky is even in every blurred copy and on every matte face;
    /// a half-white one lights a face as the half it sees; a small
    /// bright spot is the sun at its own place, its light neither lost
    /// nor counted twice. Breaks when a harmonic's factor, a solid angle
    /// or the sun's share is wrong; a picture would only be a little
    /// brighter.
    #[test]
    fn a_sky_keeps_its_light() {
        let on = |s: &Sky, n: [f64; 3]| {
            let b = basis(n);
            (0..9).map(|k| b[k] * f64::from(s.matte[k][1])).sum::<f64>()
        };
        let even = sky([64, 32], |_| [300.0; 3]);
        assert!(even.sun.is_none());
        for l in &even.soft {
            assert!(l.texels.iter().all(|c| (c[0] - MEAN).abs() < 0.01));
        }
        for n in [[0.0, 1.0, 0.0], [0.6, 0.0, 0.8], [0.0, -0.6, -0.8]] {
            assert!((on(&even, n) - f64::from(MEAN)).abs() < 0.01);
        }
        // light from above only: all, half and none of it
        let top = sky([128, 64], |d| [if d[1] > 0.0 { 2.0 } else { 0.0 }; 3]);
        let most = 2.0 * f64::from(MEAN);
        assert!((on(&top, [0.0, 1.0, 0.0]) / most - 1.0).abs() < 0.07);
        assert!((on(&top, [1.0, 0.0, 0.0]) / most - 0.5).abs() < 0.03);
        assert!(on(&top, [0.0, -1.0, 0.0]).abs() / most < 0.07);
        // a sun to the front left, 30 degrees up
        let (a, e) = (-40.0f64.to_radians(), 30.0f64.to_radians());
        let at = [a.sin() * e.cos(), e.sin(), a.cos() * e.cos()];
        let s = sky([512, 256], |d| {
            if dot(d, at) > 1.2f64.to_radians().cos() {
                [900.0, 800.0, 600.0]
            } else {
                [0.1, 0.2, 0.4]
            }
        });
        assert!((s.azimuth + 40.0).abs() < 0.5, "{}", s.azimuth);
        assert!((s.elevation - 30.0).abs() < 0.5, "{}", s.elevation);
        let sun = bright(s.sun.unwrap()) * 4.0 * f64::from(SUN_HALF).powi(2);
        let rest = f64::from(s.matte[0][1]);
        let rest = rest * 4.0 * std::f64::consts::PI * bright([0.1, 0.2, 0.4]) / 0.2;
        let whole = 4.0 * std::f64::consts::PI * f64::from(MEAN);
        assert!(
            ((sun + rest) / whole - 1.0).abs() < 0.02,
            "{sun} {rest} {whole}"
        );
        // the rays' running sums end at one
        assert_eq!(s.cells.len(), s.cells_size[0] * s.cells_size[1]);
        let last = s.cells.len() - s.cells_size[0];
        assert!((s.cells[last][0] - 1.0).abs() < 1e-5);
        assert!((s.cells.last().unwrap()[3] - 1.0).abs() < 1e-5);
    }

    /// Invariant: a colour survives its packing into 32 bits to one part
    /// in two hundred over the range of a sky. Breaks at the step to the
    /// next exponent, where a picture shows single wrong pixels.
    #[test]
    fn shared_exponents_keep_colours() {
        for x in [1e-4f32, 0.03, 0.4999, 0.9995, 1.0, 511.9, 60000.0] {
            let v = shared([x, 0.5 * x, 0.0]);
            let k = ((v >> 27) as i32 - 24) as f32;
            let back = (v & 511) as f32 * k.exp2();
            assert!((back / x - 1.0).abs() < 0.005, "{x} {back}");
        }
    }
}
