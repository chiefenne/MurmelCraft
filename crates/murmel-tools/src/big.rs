//! Large and sharp pictures (the maintainer's cards of 2026-12-13,
//! "Tiles up to 32768 px" and "1x, 2x, 3x choice"). A picture is drawn in
//! bands of rows; each band in tiles of at most one render, each tile
//! seeing its part of the view through an off-axis projection
//! ([`murmel_render::Tile`]). Supersampled, each tile is rendered k times
//! larger with k times wider lines and each pixel made the mean of its
//! k × k samples in linear light. The overlays are laid out for the
//! whole picture and drawn on each band, and the bands are streamed into
//! the PNG, so memory stays at one band whatever the picture's size.

use std::io::Write;
use std::path::Path;

use murmel_engine::Session;
use murmel_engine::i18n::I18n;
use murmel_render::{MAX_SIDE, Offscreen, Shoot, Shot, Tile, with_offscreen};

use crate::Diagnostic;
use crate::export::{Look, draw_overlays_tile};

/// The widest tile of a large picture, output pixels (rendered k times
/// wider when supersampled, at most one render).
pub const TILE: u32 = MAX_SIDE;
/// The rows of one band of a large picture.
pub const BAND: u32 = 512;

/// What writing a picture took.
pub struct Made {
    /// Renders drawn (1 for a picture in one piece).
    pub tiles: u32,
    pub adapter: String,
}

/// Draw `look` of `s` with its overlays and write it to `path` as a PNG.
pub fn write_png(s: &Session, look: &Look, i18n: &I18n, path: &Path) -> Result<Made, Diagnostic> {
    write_png_in(s, look, i18n, path, TILE, BAND)
}

/// [`write_png`] in tiles at most `tile` wide and bands of `band` rows
/// when the picture is larger than one render (or than `tile` and
/// `band`, which tests make small).
pub fn write_png_in(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    path: &Path,
    tile: u32,
    band: u32,
) -> Result<Made, Diagnostic> {
    let k = look.supersample.max(1);
    let (w, h) = (look.width, look.height);
    let whole = w * k <= MAX_SIDE && h * k <= MAX_SIDE && w <= tile && h <= tile;
    let (tw, bh) = if whole {
        (w, h)
    } else {
        (tile.min(MAX_SIDE / k).max(1), band.min(MAX_SIDE / k).max(1))
    };
    let io = |e: &dyn std::fmt::Display| {
        Diagnostic::new("RENDER004", format!("{}: {e}", path.display()))
    };
    let file = std::fs::File::create(path).map_err(|e| io(&e))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    if let Some(d) = look.dpi.filter(|d| d.is_finite() && *d > 0.0) {
        let ppm = (d / 0.0254).round() as u32;
        enc.set_pixel_dims(Some(png::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png::Unit::Meter,
        }));
    }
    let mut writer = enc.write_header().map_err(|e| io(&e))?;
    let mut stream = writer.stream_writer().map_err(|e| io(&e))?;
    let made = with_offscreen(|o| -> Result<Made, Diagnostic> {
        let mut tiles = 0;
        let mut adapter = String::new();
        let mut y0 = 0;
        while y0 < h {
            let rows = bh.min(h - y0);
            let mut strip = vec![0u8; 4 * w as usize * rows as usize];
            let mut x0 = 0;
            while x0 < w {
                let cols = tw.min(w - x0);
                let part = (!whole).then_some(Tile {
                    full: [k * w, k * h],
                    origin: [k * x0, k * y0],
                });
                let shot = sampled(o, s, look, [cols, rows], part)?;
                adapter = shot.adapter;
                tiles += 1;
                for y in 0..rows as usize {
                    let from = 4 * y * cols as usize;
                    let to = 4 * (y * w as usize + x0 as usize);
                    strip[to..to + 4 * cols as usize]
                        .copy_from_slice(&shot.rgba[from..from + 4 * cols as usize]);
                }
                x0 += cols;
            }
            let part = (!whole).then_some(Tile {
                full: [w, h],
                origin: [0, y0],
            });
            draw_overlays_tile(s, look, i18n, &mut strip, w, rows, part)?;
            stream.write_all(&strip).map_err(|e| io(&e))?;
            y0 += rows;
        }
        Ok(Made { tiles, adapter })
    })
    .map_err(|e| Diagnostic::new(e.code, e.message))??;
    stream.finish().map_err(|e| io(&e))?;
    Ok(made)
}

/// One frame of `look` (a movie's, at most one render a side times the
/// supersampling) with its overlays.
pub fn frame(
    o: &mut Offscreen<'_>,
    s: &Session,
    look: &Look,
    i18n: &I18n,
) -> Result<Shot, Diagnostic> {
    let mut shot = sampled(o, s, look, [look.width, look.height], None)?;
    crate::export::draw_overlays(s, look, i18n, &mut shot.rgba)?;
    Ok(shot)
}

/// The `size` pixels of `look` (the part `tile` of the k times larger
/// picture, or all of it), rendered k times larger and brought down to
/// `size`.
fn sampled(
    o: &mut Offscreen<'_>,
    s: &Session,
    look: &Look,
    size: [u32; 2],
    tile: Option<Tile>,
) -> Result<Shot, Diagnostic> {
    let k = look.supersample.max(1);
    let shoot = Shoot {
        width: k * size[0],
        height: k * size[1],
        line_width: (look.line_width * k as f64) as f32,
        tile,
        ..look.shoot()
    };
    let mut shot = o
        .shoot(s, &shoot)
        .map_err(|e| Diagnostic::new(e.code, e.message))?;
    if k > 1 {
        shot.rgba = downsample(&shot.rgba, shot.width, shot.height, k);
        shot.width = size[0];
        shot.height = size[1];
    }
    Ok(shot)
}

/// sRGB to linear light (IEC 61966-2-1).
fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light to sRGB.
fn srgb(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// `rgba` (`w` × `h`, straight alpha, sides multiples of `k`) brought
/// down k times: each pixel the mean of its k × k pixels in linear light
/// with premultiplied alpha, so edges blend as light does and
/// transparent samples lend no colour.
pub fn downsample(rgba: &[u8], w: u32, h: u32, k: u32) -> Vec<u8> {
    let lut: Vec<f32> = (0..=255u8).map(linear).collect();
    let (w, k) = (w as usize, k.max(1) as usize);
    let (ow, oh) = (w / k, h as usize / k);
    let mut out = vec![0u8; 4 * ow * oh];
    let n = (k * k) as f32;
    for oy in 0..oh {
        for ox in 0..ow {
            let mut sum = [0.0f32; 4];
            for dy in 0..k {
                let row = (oy * k + dy) * w;
                for dx in 0..k {
                    let i = 4 * (row + ox * k + dx);
                    let a = rgba[i + 3] as f32 / 255.0;
                    for c in 0..3 {
                        sum[c] += lut[rgba[i + c] as usize] * a;
                    }
                    sum[3] += a;
                }
            }
            let o = 4 * (oy * ow + ox);
            if sum[3] > 0.0 {
                for c in 0..3 {
                    out[o + c] = srgb(sum[c] / sum[3]);
                }
            }
            out[o + 3] = (sum[3] / n * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep: supersampling averages in linear light with premultiplied
    /// alpha: black and white make the sRGB grey of half the light
    /// (188), not 128; a transparent sample lends no colour, only its
    /// share of alpha. Breaks if the mean were taken on sRGB values
    /// (edges too dark) or on straight alpha (dark fringes on
    /// transparent pictures); the tool test checks whole pictures.
    #[test]
    fn downsample_in_linear_light() {
        let px = [
            0u8, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
        ];
        assert_eq!(downsample(&px, 2, 2, 2), vec![188, 188, 188, 255]);
        let px = [255u8, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0];
        assert_eq!(downsample(&px, 2, 2, 2), vec![255, 0, 0, 128]);
        let one = [10u8, 20, 30, 40];
        assert_eq!(downsample(&one, 1, 1, 1), one.to_vec());
    }
}
