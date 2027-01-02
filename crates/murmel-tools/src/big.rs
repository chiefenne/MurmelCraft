//! Large and sharp pictures (the maintainer's cards of 2026-12-13,
//! "Tiles up to 32768 px" and "1x, 2x, 3x choice"). A picture is drawn in
//! bands of rows; each band in tiles of at most one render, each tile
//! seeing its part of the view through an off-axis projection
//! ([`murmel_render::Tile`]). Supersampled, each tile is rendered k times
//! larger with k times wider lines and each pixel made the mean of its
//! k × k samples in linear light. The overlays are laid out for the
//! whole picture and drawn on each band, and the bands are streamed into
//! the file ([`crate::picture_file`]), so memory stays at one band
//! whatever the picture's size.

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

/// The size of a picture's pieces: whether it is drawn in one piece, the
/// widest tile and the rows of a band.
#[derive(Clone, Copy, Debug)]
pub struct Pieces {
    pub whole: bool,
    pub tile: u32,
    pub rows: u32,
    /// Output pixels drawn round each piece and left out again: what a
    /// clear body near its rim bends the light to.
    pub margin: u32,
}

/// The widest side of a render with clear bodies (water, glass), whose
/// layers take about 100 bytes a pixel on the graphics card.
const CLEAR_SIDE: u32 = 4096;

/// The pieces of `look` in tiles at most `tile` wide and bands of `band`
/// rows when the picture is larger than one render (or than `tile` and
/// `band`, which tests make small). `clear`: it shows clear bodies.
pub fn pieces(look: &Look, tile: u32, band: u32, clear: bool) -> Pieces {
    let k = look.supersample.max(1);
    let (w, h) = (look.width, look.height);
    let side = if clear { CLEAR_SIDE } else { MAX_SIDE };
    let whole = w * k <= side && h * k <= side && w <= tile && h <= tile;
    // An eighth of the picture, but half of a render stays for the piece.
    let margin = if clear && !whole {
        (w.max(h) / 8).min(side / k / 4)
    } else {
        0
    };
    if whole {
        Pieces {
            whole,
            tile: w,
            rows: h,
            margin,
        }
    } else {
        Pieces {
            whole,
            tile: tile.min(side / k - 2 * margin).max(1),
            rows: band.min(side / k - 2 * margin).max(1),
            margin,
        }
    }
}

/// Draw `look` of `s` with its overlays band by band, from the top, in
/// the pieces `p`, giving each band (RGBA, straight alpha, the
/// picture's width) and its rows to `each`.
pub fn bands(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    p: Pieces,
    mut each: impl FnMut(&[u8], u32) -> Result<(), Diagnostic>,
) -> Result<Made, Diagnostic> {
    let k = look.supersample.max(1);
    let (w, h) = (look.width, look.height);
    let progress = crate::movie::progress();
    let all = (h.div_ceil(p.rows) * w.div_ceil(p.tile)) as f32;
    with_offscreen(|o| -> Result<Made, Diagnostic> {
        let mut tiles = 0;
        let mut adapter = String::new();
        let mut y0 = 0;
        while y0 < h {
            let rows = p.rows.min(h - y0);
            let mut strip = vec![0u8; 4 * w as usize * rows as usize];
            let mut x0 = 0;
            while x0 < w {
                let cols = p.tile.min(w - x0);
                let (left, top) = (p.margin.min(x0), p.margin.min(y0));
                let wide = left + cols + p.margin.min(w - x0 - cols);
                let high = top + rows + p.margin.min(h - y0 - rows);
                let part = (!p.whole).then_some(Tile {
                    full: [k * w, k * h],
                    origin: [k * (x0 - left), k * (y0 - top)],
                });
                let shot = sampled(o, s, look, [wide, high], part, &mut |f| {
                    progress.share((tiles as f32 + f) / all)
                })?;
                adapter = shot.adapter;
                tiles += 1;
                for y in 0..rows as usize {
                    let from = 4 * ((y + top as usize) * wide as usize + left as usize);
                    let to = 4 * (y * w as usize + x0 as usize);
                    strip[to..to + 4 * cols as usize]
                        .copy_from_slice(&shot.rgba[from..from + 4 * cols as usize]);
                }
                x0 += cols;
            }
            let part = (!p.whole).then_some(Tile {
                full: [w, h],
                origin: [0, y0],
            });
            draw_overlays_tile(s, look, i18n, &mut strip, w, rows, part)?;
            each(&strip, rows)?;
            y0 += rows;
        }
        Ok(Made { tiles, adapter })
    })
    .map_err(|e| Diagnostic::new(e.code, e.message))?
}

/// One frame of `look` (a movie's, at most one render a side times the
/// supersampling) with its overlays.
pub fn frame(
    o: &mut Offscreen<'_>,
    s: &Session,
    look: &Look,
    i18n: &I18n,
    watch: murmel_render::Watch<'_>,
) -> Result<Shot, Diagnostic> {
    let mut shot = sampled(o, s, look, [look.width, look.height], None, watch)?;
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
    watch: murmel_render::Watch<'_>,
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
        .shoot_watched(s, &shoot, watch)
        .map_err(|e| match e.code {
            "RENDER008" => {
                Diagnostic::new("EXPORT006", "the picture was stopped; nothing was written")
            }
            code => Diagnostic::new(code, e.message),
        })?;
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
