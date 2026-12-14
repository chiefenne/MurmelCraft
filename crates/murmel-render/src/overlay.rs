//! Overlays of exported pictures and movies (`export.image`,
//! `export.movie`): the colour legend ([`murmel_engine::Legend`]) and the
//! axis triad, drawn on the CPU with vello_cpu (Apache-2.0 OR MIT) over the
//! rendered image, so they need no window. They follow the window's
//! legend and triad (`panels.rs`, `viewport.rs`): the same tokens, the
//! same sizes in points, times `scale` pixels per point, Inter for text
//! (SIL OFL, assets/fonts).

use std::sync::Arc;

use murmel_engine::export_look::{Anchor, Orientation, WatermarkMode};
use murmel_engine::i18n::I18n;
use murmel_engine::legend::{Body, Entry, Legend, Ramp};
use murmel_engine::{Camera, Rgb, Tokens};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello_cpu::color::PremulRgba8;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Line, Rect, RoundedRect, Shape, Stroke};
use vello_cpu::peniko::{Blob, Extend, FontData, ImageQuality, ImageSampler};
use vello_cpu::{
    CompositeMode, Glyph, Image, ImageSource, Pixmap, PixmapMut, RasterizerSettings, RenderContext,
    RenderMode, Resources,
};

use crate::RenderError;

const INTER: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");

/// Inset of the legend from the top left corner, points (the window's
/// legend sits under the view note, which exports leave out).
const LEGEND_AT: (f64, f64) = (16.0, 16.0);
/// Text sizes of the window's legend and triad, points.
const TEXT: f32 = 12.0;
const SMALL: f32 = 11.0;
/// Height of the colour bar of a ramp, points.
const BAR: f64 = 160.0;
/// Width of the colour bar, points.
const BAR_W: f64 = 14.0;
/// Opacity of the legend's panel, as in the window.
const PANEL_ALPHA: f32 = 0.92;
/// Room between two legends side by side, points.
const LEGEND_GAP: f64 = 8.0;
/// Length of a lying colour bar, points.
const BAR_H: f64 = 200.0;
/// Room between overlays stacked at one place, points.
const STACK_GAP: f64 = 8.0;
/// The triad's square, points: its middle 48 points in from the corner,
/// as in the window.
const TRIAD_BOX: f64 = 96.0;

/// Where the legend, the triad and the caption sit, and how the legend's
/// bars run (the maintainer's card of 2026-12-13, "Anchors, legend turn,
/// size"). The default is the window's layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub legend: Anchor,
    pub orientation: Orientation,
    pub triad: Anchor,
    pub caption: Anchor,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            legend: Anchor::TopLeft,
            orientation: Orientation::Vertical,
            triad: Anchor::BottomLeft,
            caption: Anchor::BottomRight,
        }
    }
}

/// A text over the picture: lines of `text` at `pt` points, at an
/// anchor, in a colour (default: the theme's text) and opacity, on a
/// panel like the legend's or bare.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBlock {
    pub text: String,
    pub at: Anchor,
    pub pt: f32,
    pub color: Option<Rgb>,
    pub opacity: f32,
    pub panel: bool,
}

/// A raster picture to draw over the picture (a logo), at its size in
/// pixels: `width` × `height` RGBA8 rows, sRGB, straight alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The logo at an anchor (the maintainer's card of 2026-12-13, "PNG and
/// SVG").
pub struct Logo<'a> {
    pub picture: &'a Picture,
    pub at: Anchor,
    pub opacity: f32,
}

/// What a watermark shows.
pub enum Mark<'a> {
    /// One line of text at `pt` points, in a colour (default: the
    /// theme's text).
    Text {
        text: &'a str,
        pt: f32,
        color: Option<Rgb>,
    },
    Picture(&'a Picture),
}

/// A faint mark over the picture: repeated across it, turned 30
/// degrees, or once at an anchor (card "Corner, diagonal choice").
pub struct Watermark<'a> {
    pub mark: Mark<'a>,
    pub mode: WatermarkMode,
    pub at: Anchor,
    pub opacity: f32,
}

/// What to draw over a picture.
pub struct Overlays<'a> {
    pub legend: Option<&'a Legend>,
    /// The colour bars of their own ([`Legend::own_bars`]: streamlines,
    /// arrows), right of the legend, each titled "Streamlines · field".
    pub own_bars: &'a [Legend],
    /// The camera whose axes the triad shows (bottom left).
    pub triad: Option<&'a Camera>,
    /// A line of text in a panel at the bottom right: the time and step
    /// of a time series (the maintainer's card of 2026-11-24, "Time
    /// label, optional").
    pub caption: Option<&'a str>,
    /// Titles, your texts and the timestamp, in the order they stack.
    pub texts: &'a [TextBlock],
    pub place: Placement,
    pub logo: Option<Logo<'a>>,
    pub watermark: Option<Watermark<'a>>,
    pub i18n: &'a I18n,
    pub tokens: &'a Tokens,
    pub dark: bool,
    /// Pixels per point: 1 draws the window's sizes, 2 twice as large.
    pub scale: f32,
}

impl Overlays<'_> {
    pub fn is_empty(&self) -> bool {
        self.legend.is_none()
            && self.own_bars.is_empty()
            && self.triad.is_none()
            && self.caption.is_none()
            && self.texts.is_empty()
            && self.logo.is_none()
            && self.watermark.is_none()
    }
}

/// Draw `o` over `rgba` (`width` × `height` RGBA8 rows, sRGB, straight
/// alpha) in place.
pub fn draw(rgba: &mut [u8], width: u32, height: u32, o: &Overlays<'_>) -> Result<(), RenderError> {
    draw_tile(rgba, width, height, None, o)
}

/// Draw the part of `o` that falls in `tile` of a larger picture over
/// `rgba` (`width` × `height`, that part of the picture): the overlays
/// are laid out for the whole picture, so tiles laid side by side show
/// them as one picture would. `None`: `rgba` is the whole picture.
pub fn draw_tile(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    tile: Option<crate::Tile>,
    o: &Overlays<'_>,
) -> Result<(), RenderError> {
    if o.is_empty() {
        return Ok(());
    }
    let size_err = || {
        RenderError::new(
            "RENDER003",
            format!("{width} x {height} is outside 1..{}", crate::MAX_SIDE),
        )
    };
    let w = u16::try_from(width).map_err(|_| size_err())?;
    let h = u16::try_from(height).map_err(|_| size_err())?;
    if w == 0 || h == 0 || rgba.len() != 4 * width as usize * height as usize {
        return Err(size_err());
    }
    let font = FontRef::new(INTER)
        .map_err(|e| RenderError::new("RENDER005", format!("Inter-Regular.ttf: {e}")))?;
    let mut p = Painter {
        ctx: RenderContext::new(w, h),
        res: Resources::new(),
        data: FontData::new(Blob::from(INTER.to_vec()), 0),
        font,
        scale: o.scale.max(0.05) as f64,
        dry: false,
        base: tile.map_or(Affine::IDENTITY, |t| {
            Affine::translate((-(t.origin[0] as f64), -(t.origin[1] as f64)))
        }),
    };
    p.ctx.set_transform(p.base);
    let palette = o.tokens.palette(o.dark);
    let full = tile.map_or([width, height], |t| t.full);
    let (wp, hp) = (full[0] as f64 / p.scale, full[1] as f64 / p.scale);
    // Each overlay is measured first (a dry run), then placed: overlays
    // at one anchor stack away from its edge in this order from the top
    // (bottom anchors from the bottom in the reverse order, so the triad
    // stays in its corner), 16 points in from the edges (the triad's box
    // holds its own margin).
    let mut blocks: Vec<Block> = Vec::new();
    if let Some(l) = &o.logo {
        blocks.push(Block {
            what: What::Logo,
            at: l.at,
            size: (0.0, 0.0),
        });
    }
    for (k, t) in o.texts.iter().enumerate() {
        blocks.push(Block {
            what: What::Text(k),
            at: t.at,
            size: (0.0, 0.0),
        });
    }
    if o.legend.is_some() || !o.own_bars.is_empty() {
        let at = o.place.legend;
        // The legend sits after the texts at its anchor, so a title at
        // the top left stays above it.
        blocks.push(Block {
            what: What::Legend,
            at,
            size: (0.0, 0.0),
        });
    }
    if o.caption.is_some_and(|t| !t.is_empty()) {
        blocks.push(Block {
            what: What::Caption,
            at: o.place.caption,
            size: (0.0, 0.0),
        });
    }
    if let Some(w) = o
        .watermark
        .as_ref()
        .filter(|w| w.mode == WatermarkMode::Corner)
    {
        blocks.push(Block {
            what: What::Watermark,
            at: w.at,
            size: (0.0, 0.0),
        });
    }
    if o.triad.is_some() {
        blocks.push(Block {
            what: What::Triad,
            at: o.place.triad,
            size: (TRIAD_BOX, TRIAD_BOX),
        });
    }
    p.dry = true;
    for b in &mut blocks {
        if b.what != What::Triad {
            b.size = p.block(b.what, (0.0, 0.0), o, palette);
        }
    }
    p.dry = false;
    // A diagonal watermark lies under every other overlay.
    if let Some(w) = o
        .watermark
        .as_ref()
        .filter(|w| w.mode == WatermarkMode::Diagonal)
    {
        p.diagonal(w, palette, (wp, hp));
    }
    for (b, at) in blocks.iter().zip(place(&blocks, wp, hp)) {
        p.block(b.what, at, o, palette);
    }
    premultiply(rgba);
    let target = PixmapMut::new(w, h, rgba)
        .ok_or_else(|| RenderError::new("RENDER002", "overlay buffer"))?;
    p.ctx.render_with(
        target,
        &mut p.res,
        RasterizerSettings {
            render_mode: RenderMode::OptimizeSpeed,
            composite_mode: CompositeMode::SrcOver,
            ..Default::default()
        },
    );
    unpremultiply(rgba);
    Ok(())
}

struct Painter<'f> {
    ctx: RenderContext,
    res: Resources,
    data: FontData,
    font: FontRef<'f>,
    /// Pixels per point.
    scale: f64,
    /// Measure only: the drawing calls draw nothing.
    dry: bool,
    /// Pixels of the whole picture to those of the part drawn (a tile
    /// of a larger picture); identity for a whole picture.
    base: Affine,
}

/// What a block of the overlay layout holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Logo,
    Watermark,
    Legend,
    Caption,
    Triad,
    /// The text of `Overlays::texts` at this index.
    Text(usize),
}

/// An overlay to place: what, where, and its size in points.
struct Block {
    what: What,
    at: Anchor,
    size: (f64, f64),
}

/// The top left corner of each block in a `w` × `h` point picture:
/// blocks at one anchor stack away from its edge (a middle anchor
/// centres the stack), inset 16 points from the edges (the triad's box
/// holds its own margin).
fn place(blocks: &[Block], w: f64, h: f64) -> Vec<(f64, f64)> {
    let mut out = vec![(0.0, 0.0); blocks.len()];
    let inset = |k: usize| {
        if blocks[k].what == What::Triad {
            0.0
        } else {
            LEGEND_AT.0
        }
    };
    // Corners first: a stack at the middle of the top or bottom edge
    // then moves clear of the corner stacks it would cover.
    let order = [
        Anchor::TopLeft,
        Anchor::TopRight,
        Anchor::BottomLeft,
        Anchor::BottomRight,
        Anchor::Left,
        Anchor::Right,
        Anchor::Top,
        Anchor::Bottom,
    ];
    let mut corners: Vec<usize> = Vec::new();
    for anchor in order {
        let mine: Vec<usize> = (0..blocks.len())
            .filter(|&k| blocks[k].at == anchor)
            .collect();
        let Some(&first) = mine.first() else {
            continue;
        };
        let (gx, gy) = anchor.grid();
        let total: f64 = mine.iter().map(|&k| blocks[k].size.1).sum::<f64>()
            + STACK_GAP * (mine.len() as f64 - 1.0);
        // The next free edge: from the top down, from the bottom up (in
        // reverse order, so the last block sits at the edge), or from
        // the top of the centred stack down.
        let mut y = match gy {
            0 => inset(first),
            1 => (h - total) / 2.0,
            _ => h,
        };
        let order: Vec<usize> = if gy == 2 {
            mine.iter().rev().copied().collect()
        } else {
            mine.clone()
        };
        for (n, k) in order.into_iter().enumerate() {
            let (bw, bh) = blocks[k].size;
            let x = match gx {
                0 => inset(k),
                1 => (w - bw) / 2.0,
                _ => w - inset(k) - bw,
            };
            let top = if gy == 2 {
                if n == 0 {
                    y -= inset(k);
                }
                y -= bh;
                let t = y;
                y -= STACK_GAP;
                t
            } else {
                let t = y;
                y += bh + STACK_GAP;
                t
            };
            out[k] = (x, top);
        }
        if gx == 1 && gy != 1 {
            // Move the stack down (top) or up (bottom) past every corner
            // block it overlaps.
            let mut shift: f64 = 0.0;
            for &k in &mine {
                let (x, y) = out[k];
                let (bw, bh) = blocks[k].size;
                for &c in &corners {
                    let (cx, cy) = out[c];
                    let (cw, ch) = blocks[c].size;
                    let apart = x + bw <= cx || cx + cw <= x || y + bh <= cy || cy + ch <= y;
                    if !apart {
                        shift = if gy == 0 {
                            shift.max(cy + ch + STACK_GAP - y)
                        } else {
                            shift.min(cy - STACK_GAP - (y + bh))
                        };
                    }
                }
            }
            for &k in &mine {
                out[k].1 += shift;
            }
        } else if gx != 1 && gy != 1 {
            corners.extend(&mine);
        }
    }
    out
}

fn paint(c: Rgb, alpha: f32) -> AlphaColor<Srgb> {
    AlphaColor::from_rgba8(
        c.0[0],
        c.0[1],
        c.0[2],
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

impl Painter<'_> {
    /// Glyphs of `text` at `pt` points, from x = 0 on the baseline, and the
    /// advance width in points. Simple left-to-right layout (legend text
    /// is short labels and numbers).
    fn layout(&self, text: &str, pt: f32) -> (Vec<Glyph>, f64) {
        let px = pt * self.scale as f32;
        let map = self.font.charmap();
        let metrics = self
            .font
            .glyph_metrics(Size::new(px), LocationRef::default());
        let mut x = 0.0f32;
        let mut glyphs = Vec::with_capacity(text.len());
        for ch in text.chars() {
            let id = map.map(ch).unwrap_or(GlyphId::NOTDEF);
            glyphs.push(Glyph {
                id: id.to_u32(),
                x,
                y: 0.0,
            });
            x += metrics.advance_width(id).unwrap_or(0.0);
        }
        (glyphs, x as f64 / self.scale)
    }

    fn text_width(&self, text: &str, pt: f32) -> f64 {
        self.layout(text, pt).1
    }

    /// Ascent and cap height of the font at `pt` points, in points.
    fn ascent_cap(&self, pt: f32) -> (f64, f64) {
        let m = self.font.metrics(Size::new(pt), LocationRef::default());
        let cap = m.cap_height.unwrap_or(0.7 * pt);
        (m.ascent as f64, cap as f64)
    }

    /// Draw `text` with its baseline at (`x`, `y`) points.
    fn text(&mut self, text: &str, pt: f32, x: f64, y: f64, color: AlphaColor<Srgb>) {
        if self.dry {
            return;
        }
        let (glyphs, _) = self.layout(text, pt);
        let s = self.scale;
        self.ctx
            .set_transform(self.base * Affine::translate((x * s, y * s)));
        self.ctx.set_paint(color);
        self.ctx
            .glyph_run(&mut self.res, &self.data)
            .font_size(pt * s as f32)
            .fill_glyphs(glyphs.into_iter());
        self.ctx.set_transform(self.base);
    }

    /// Text placed with its top at `top` like an egui label of `pt`.
    fn label(&mut self, text: &str, pt: f32, x: f64, top: f64, color: AlphaColor<Srgb>) {
        let (ascent, _) = self.ascent_cap(pt);
        // egui rows are about 1.2 em; Inter's ascent is about 0.97 em.
        let lead = (1.2 * pt as f64 - ascent) * 0.35;
        self.text(text, pt, x, top + lead + ascent, color);
    }

    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, color: AlphaColor<Srgb>) {
        if self.dry {
            return;
        }
        let s = self.scale;
        self.ctx.set_paint(color);
        self.ctx
            .fill_rect(&Rect::new(x0 * s, y0 * s, x1 * s, y1 * s));
    }

    fn rounded(&mut self, r: Rect, radius: f64, color: AlphaColor<Srgb>) {
        if self.dry {
            return;
        }
        let s = self.scale;
        let path =
            RoundedRect::new(r.x0 * s, r.y0 * s, r.x1 * s, r.y1 * s, radius * s).to_path(0.1);
        self.ctx.set_paint(color);
        self.ctx.fill_path(&path);
    }

    fn line(&mut self, a: (f64, f64), b: (f64, f64), width: f64, color: AlphaColor<Srgb>) {
        if self.dry {
            return;
        }
        let s = self.scale;
        let path: BezPath = Line::new((a.0 * s, a.1 * s), (b.0 * s, b.1 * s)).to_path(0.1);
        self.ctx
            .set_stroke(Stroke::new(width * s).with_caps(Cap::Round));
        self.ctx.set_paint(color);
        self.ctx.stroke_path(&path);
    }

    /// The window's legend of categories: a title, then one row per
    /// entry with a 10-point swatch, 18 points apart, or all entries in
    /// one row when the legend lies. Returns its size.
    #[allow(clippy::too_many_arguments)]
    fn categories(
        &mut self,
        title: &str,
        entries: &[Entry],
        o: &Overlays<'_>,
        palette: &murmel_engine::theme::Palette,
        (x, y): (f64, f64),
        lying: bool,
    ) -> (f64, f64) {
        let names: Vec<String> = entries.iter().map(|e| e.label.text(o.i18n)).collect();
        let line = 18.0;
        let title_w = self.text_width(title, TEXT);
        let (w, h) = if lying {
            let row: f64 = names
                .iter()
                .map(|n| self.text_width(n, TEXT) + 18.0)
                .sum::<f64>()
                + 14.0 * (names.len().max(1) - 1) as f64;
            (row.max(title_w) + 20.0, 2.0 * line + 10.0)
        } else {
            let widest = names
                .iter()
                .map(|n| self.text_width(n, TEXT) + 18.0)
                .fold(title_w, f64::max);
            (widest + 20.0, line * (names.len() + 1) as f64 + 10.0)
        };
        self.rounded(
            Rect::new(x, y, x + w, y + h),
            6.0,
            paint(palette.bg_panel, PANEL_ALPHA),
        );
        let mut top = y + 5.0;
        self.label(
            title,
            TEXT,
            x + 10.0,
            top,
            paint(palette.text_secondary, 1.0),
        );
        let mut left = x + 10.0;
        if lying {
            top += line;
        }
        for (e, name) in entries.iter().zip(&names) {
            if !lying {
                top += line;
            }
            self.rounded(
                Rect::new(left, top + 3.0, left + 10.0, top + 13.0),
                2.0,
                paint(e.color, 1.0),
            );
            self.label(
                name,
                TEXT,
                left + 18.0,
                top,
                paint(palette.text_primary, 1.0),
            );
            if lying {
                left += self.text_width(name, TEXT) + 18.0 + 14.0;
            }
        }
        (w, h)
    }

    /// A vertical colour bar, high values on top, with the ticks to its
    /// right; flat bands when the ramp is banded, marks for contour
    /// levels and the quality threshold. Returns its size.
    fn ramp(
        &mut self,
        title: &str,
        r: &Ramp,
        palette: &murmel_engine::theme::Palette,
        (x, y): (f64, f64),
        lying: bool,
    ) -> (f64, f64) {
        let title = match &r.unit {
            Some(u) if !u.is_empty() => format!("{title} ({u})"),
            _ => title.to_string(),
        };
        if lying {
            return self.lying_ramp(&title, r, palette, (x, y));
        }
        let labels: Vec<(f64, String)> = r.ticks.iter().map(|&t| (t, r.tick_label(t))).collect();
        let label_w = labels
            .iter()
            .map(|(_, l)| self.text_width(l, SMALL))
            .fold(0.0, f64::max);
        let pad = 10.0;
        let width = (BAR_W + 8.0 + label_w).max(self.text_width(&title, TEXT)) + 2.0 * pad;
        let bar_top = y + pad + 22.0;
        let height = 22.0 + BAR + 2.0 * pad + 6.0;
        self.rounded(
            Rect::new(x, y, x + width, y + height),
            6.0,
            paint(palette.bg_panel, PANEL_ALPHA),
        );
        self.label(
            &title,
            TEXT,
            x + pad,
            y + pad - 3.0,
            paint(palette.text_secondary, 1.0),
        );
        let (bx0, bx1) = (x + pad, x + pad + BAR_W);
        let at = |v: f64| bar_top + BAR * (1.0 - r.position(v).clamp(0.0, 1.0));
        // The bar: flat bands, or one slice per pixel row.
        match r.bands.filter(|&n| n > 0) {
            Some(n) => {
                for k in 0..n {
                    let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                    let c = r.sample((t0 + t1) / 2.0);
                    self.rect(
                        bx0,
                        bar_top + BAR * (1.0 - t1),
                        bx1,
                        bar_top + BAR * (1.0 - t0),
                        paint(c, 1.0),
                    );
                }
            }
            None => {
                let rows = (BAR * self.scale).ceil().max(1.0) as usize;
                for k in 0..rows {
                    let t = (k as f64 + 0.5) / rows as f64;
                    let (y0, y1) = (
                        bar_top + BAR * (1.0 - (k + 1) as f64 / rows as f64),
                        bar_top + BAR * (1.0 - k as f64 / rows as f64),
                    );
                    self.rect(bx0, y0, bx1, y1, paint(r.sample(t), 1.0));
                }
            }
        }
        let ink = paint(palette.text_primary, 1.0);
        for &c in &r.contours {
            if r.position(c).is_finite() && (0.0..=1.0).contains(&r.position(c)) {
                let yy = at(c);
                self.line((bx0, yy), (bx1, yy), 1.0, paint(palette.text_primary, 0.8));
            }
        }
        if let Some(t) = r.threshold {
            let yy = at(t);
            self.line(
                (bx0 - 3.0, yy),
                (bx1 + 3.0, yy),
                2.0,
                paint(palette.accent, 1.0),
            );
        }
        let (_, cap) = self.ascent_cap(SMALL);
        for (v, l) in &labels {
            let yy = at(*v);
            self.line((bx1, yy), (bx1 + 4.0, yy), 1.0, ink);
            self.text(l, SMALL, bx1 + 8.0, yy + cap / 2.0, ink);
        }
        (width, height)
    }

    /// The colour bar lying, `BAR_H` points long, low values on the
    /// left, the ticks under it.
    fn lying_ramp(
        &mut self,
        title: &str,
        r: &Ramp,
        palette: &murmel_engine::theme::Palette,
        (x, y): (f64, f64),
    ) -> (f64, f64) {
        let labels: Vec<(f64, String, f64)> = r
            .ticks
            .iter()
            .map(|&t| {
                let l = r.tick_label(t);
                let w = self.text_width(&l, SMALL);
                (t, l, w)
            })
            .collect();
        // Room for the first and last labels, centred on their ticks.
        let margin = labels.iter().map(|l| l.2 / 2.0).fold(0.0, f64::max);
        let pad = 10.0;
        let width = (BAR_H + 2.0 * margin).max(self.text_width(title, TEXT)) + 2.0 * pad;
        let bar_top = y + pad + 22.0;
        let height = 22.0 + BAR_W + 8.0 + 1.2 * SMALL as f64 + 2.0 * pad - 6.0;
        self.rounded(
            Rect::new(x, y, x + width, y + height),
            6.0,
            paint(palette.bg_panel, PANEL_ALPHA),
        );
        self.label(
            title,
            TEXT,
            x + pad,
            y + pad - 3.0,
            paint(palette.text_secondary, 1.0),
        );
        let bx0 = x + pad + margin;
        let (by0, by1) = (bar_top, bar_top + BAR_W);
        let at = |v: f64| bx0 + BAR_H * r.position(v).clamp(0.0, 1.0);
        match r.bands.filter(|&n| n > 0) {
            Some(n) => {
                for k in 0..n {
                    let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                    let c = r.sample((t0 + t1) / 2.0);
                    self.rect(bx0 + BAR_H * t0, by0, bx0 + BAR_H * t1, by1, paint(c, 1.0));
                }
            }
            None => {
                let cols = (BAR_H * self.scale).ceil().max(1.0) as usize;
                for k in 0..cols {
                    let t = (k as f64 + 0.5) / cols as f64;
                    let (x0, x1) = (
                        bx0 + BAR_H * k as f64 / cols as f64,
                        bx0 + BAR_H * (k + 1) as f64 / cols as f64,
                    );
                    self.rect(x0, by0, x1, by1, paint(r.sample(t), 1.0));
                }
            }
        }
        let ink = paint(palette.text_primary, 1.0);
        for &c in &r.contours {
            if r.position(c).is_finite() && (0.0..=1.0).contains(&r.position(c)) {
                let xx = at(c);
                self.line((xx, by0), (xx, by1), 1.0, paint(palette.text_primary, 0.8));
            }
        }
        if let Some(t) = r.threshold {
            let xx = at(t);
            self.line(
                (xx, by0 - 3.0),
                (xx, by1 + 3.0),
                2.0,
                paint(palette.accent, 1.0),
            );
        }
        for (v, l, w) in &labels {
            let xx = at(*v);
            self.line((xx, by1), (xx, by1 + 4.0), 1.0, ink);
            self.label(l, SMALL, xx - w / 2.0, by1 + 6.0, ink);
        }
        (width, height)
    }

    /// Lines of `text` at `pt` points in a panel (or bare) from
    /// (`x`, `y`), each line aligned left, centred or right (`align`
    /// 0, 1, 2) in the block. Returns its size.
    #[allow(clippy::too_many_arguments)]
    fn lines(
        &mut self,
        text: &str,
        pt: f32,
        color: AlphaColor<Srgb>,
        panel: Option<AlphaColor<Srgb>>,
        align: u8,
        (x, y): (f64, f64),
    ) -> (f64, f64) {
        let pad = 10.0;
        let rows: Vec<&str> = text.lines().collect();
        let widths: Vec<f64> = rows.iter().map(|l| self.text_width(l, pt)).collect();
        let inner = widths.iter().copied().fold(0.0, f64::max);
        let line = 1.2 * pt as f64;
        let w = inner + 2.0 * pad;
        let h = line * rows.len().max(1) as f64 + 2.0 * pad - 6.0;
        if let Some(bg) = panel {
            self.rounded(Rect::new(x, y, x + w, y + h), 6.0, bg);
        }
        for (k, (row, rw)) in rows.iter().zip(&widths).enumerate() {
            let left = x + pad + (inner - rw) * align as f64 / 2.0;
            self.label(row, pt, left, y + pad - 3.0 + k as f64 * line, color);
        }
        (w, h)
    }

    /// The window's axis triad: 28 points long from the middle of its
    /// `TRIAD_BOX` square at `origin`, X red, Y green, Z blue, the axis
    /// pointing away drawn first.
    fn triad(&mut self, cam: &Camera, tokens: &Tokens, (x, y): (f64, f64)) {
        let t = &tokens.mesh;
        let origin = (x + TRIAD_BOX / 2.0, y + TRIAD_BOX / 2.0);
        let (right, up) = cam.basis();
        let to_eye = cam.to_eye();
        let len = 28.0;
        let mut axes = [
            ([1.0, 0.0, 0.0], t.axis_x, "X"),
            ([0.0, 1.0, 0.0], t.axis_y, "Y"),
            ([0.0, 0.0, 1.0], t.axis_z, "Z"),
        ];
        let dot = |a: [f64; 3], b: glam::DVec3| a[0] * b.x + a[1] * b.y + a[2] * b.z;
        axes.sort_by(|a, b| dot(a.0, to_eye).total_cmp(&dot(b.0, to_eye)));
        let (_, cap) = self.ascent_cap(SMALL);
        for (dir, c, label) in axes {
            let (sx, sy) = (dot(dir, right), dot(dir, up));
            let end = (origin.0 + sx * len, origin.1 - sy * len);
            self.line(origin, end, 2.0, paint(c, 1.0));
            let at = (
                origin.0 + (end.0 - origin.0) * 1.3,
                origin.1 + (end.1 - origin.1) * 1.3,
            );
            let w = self.text_width(label, SMALL);
            self.text(
                label,
                SMALL,
                at.0 - w / 2.0,
                at.1 + cap / 2.0,
                paint(c, 1.0),
            );
        }
    }
}

/// Draw `chart` (D268) as a `width` × `height` RGBA8 picture (sRGB,
/// straight alpha) at `scale` pixels per point, with its background, in
/// `colors`: the same layout the window and the SVG export use
/// ([`murmel_engine::chart::Chart::layout`]), text in Inter.
pub fn chart_picture(
    chart: &murmel_engine::chart::Chart,
    width: u32,
    height: u32,
    scale: f32,
    colors: &murmel_engine::chart::ChartColorsResolved,
) -> Result<Vec<u8>, RenderError> {
    prims_picture(width, height, scale, colors, &|w, h, measure| {
        chart.layout(w, h, true, measure)
    })
}

/// Places chart primitives in a `w` × `h` point rectangle, given a text
/// measure (the width of a text at a size in points).
pub type Layout<'a> =
    dyn Fn(f64, f64, &dyn Fn(&str, f64) -> f64) -> Vec<murmel_engine::chart::Prim> + 'a;

/// The primitives `layout` places in a `w` × `h` point rectangle (with
/// the text widths of Inter) as RGBA pixels, `scale` pixels a point: the
/// Run monitor's export as the chart's.
pub fn prims_picture(
    width: u32,
    height: u32,
    scale: f32,
    colors: &murmel_engine::chart::ChartColorsResolved,
    layout: &Layout<'_>,
) -> Result<Vec<u8>, RenderError> {
    use murmel_engine::chart::{Anchor, Prim};
    let size_err = || {
        RenderError::new(
            "RENDER003",
            format!("{width} x {height} is outside 1..{}", crate::MAX_SIDE),
        )
    };
    if width == 0 || height == 0 || width > crate::MAX_SIDE || height > crate::MAX_SIDE {
        return Err(size_err());
    }
    let w = u16::try_from(width).map_err(|_| size_err())?;
    let h = u16::try_from(height).map_err(|_| size_err())?;
    let font = FontRef::new(INTER)
        .map_err(|e| RenderError::new("RENDER005", format!("Inter-Regular.ttf: {e}")))?;
    let mut p = Painter {
        ctx: RenderContext::new(w, h),
        res: Resources::new(),
        data: FontData::new(Blob::from(INTER.to_vec()), 0),
        font,
        scale: scale.max(0.05) as f64,
        dry: false,
        base: Affine::IDENTITY,
    };
    let (wp, hp) = (width as f64 / p.scale, height as f64 / p.scale);
    let prims = {
        let measure = |t: &str, pt: f64| p.text_width(t, pt as f32);
        layout(wp, hp, &measure)
    };
    for q in prims {
        match q {
            Prim::Rect { rect, ink } => p.rect(
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                paint(colors.of(ink), 1.0),
            ),
            Prim::Polyline { points, width, ink } => {
                p.polyline(&points, width, paint(colors.of(ink), 1.0))
            }
            Prim::Text {
                text,
                at,
                size,
                anchor,
                ink,
            } => {
                let tw = p.text_width(&text, size as f32);
                let x = match anchor {
                    Anchor::Start => at[0],
                    Anchor::Middle => at[0] - tw / 2.0,
                    Anchor::End => at[0] - tw,
                };
                p.text(&text, size as f32, x, at[1], paint(colors.of(ink), 1.0));
            }
        }
    }
    let mut rgba = vec![0u8; 4 * width as usize * height as usize];
    let target = PixmapMut::new(w, h, &mut rgba)
        .ok_or_else(|| RenderError::new("RENDER002", "chart buffer"))?;
    p.ctx.render_with(
        target,
        &mut p.res,
        RasterizerSettings {
            render_mode: RenderMode::OptimizeQuality,
            composite_mode: CompositeMode::SrcOver,
            ..Default::default()
        },
    );
    unpremultiply(&mut rgba);
    Ok(rgba)
}

impl Painter<'_> {
    /// The colour schlieren's wheel under `title`, from `x`: hue the
    /// direction in the image (right at 0°, counter-clockwise), the
    /// brightness the size; its width.
    fn hue_wheel(
        &mut self,
        title: &str,
        palette: &murmel_engine::theme::Palette,
        (x, y): (f64, f64),
    ) -> (f64, f64) {
        let pad = 10.0;
        let r = 0.5 * BAR * 0.6;
        let width = (2.0 * r).max(self.text_width(title, TEXT)) + 2.0 * pad;
        let height = 22.0 + 2.0 * r + 2.0 * pad + 6.0;
        self.rounded(
            Rect::new(x, y, x + width, y + height),
            6.0,
            paint(palette.bg_panel, PANEL_ALPHA),
        );
        self.label(
            title,
            TEXT,
            x + pad,
            y + pad - 3.0,
            paint(palette.text_secondary, 1.0),
        );
        let c = (x + 0.5 * width, y + pad + 22.0 + r);
        let s = self.scale;
        let (rings, sectors) = (12, 72);
        for i in 0..rings {
            let (r0, r1) = (
                r * i as f64 / rings as f64,
                r * (i + 1) as f64 / rings as f64,
            );
            for j in 0..sectors {
                let (a0, a1) = (
                    std::f64::consts::TAU * j as f64 / sectors as f64,
                    std::f64::consts::TAU * (j + 1) as f64 / sectors as f64,
                );
                let (rm, am) = (0.5 * (r0 + r1) / r, 0.5 * (a0 + a1));
                let rgb = murmel_engine::schlieren::hue_rgb(rm * am.cos(), rm * am.sin());
                // Screen y grows downward: up in the image is -y.
                let at = |rr: f64, a: f64| ((c.0 + rr * a.cos()) * s, (c.1 - rr * a.sin()) * s);
                let mut path = BezPath::new();
                path.move_to(at(r0, a0));
                path.line_to(at(r1, a0));
                path.line_to(at(r1, a1));
                path.line_to(at(r0, a1));
                path.close_path();
                if !self.dry {
                    self.ctx.set_paint(paint(rgb, 1.0));
                    self.ctx.fill_path(&path);
                }
            }
        }
        (width, height)
    }

    /// `pic` with its top left corner at `at` (snapped to whole pixels,
    /// so a logo at its own size stays sharp), `opacity` times its own
    /// alpha; its size in points.
    fn picture(&mut self, pic: &Picture, at: (f64, f64), opacity: f32) -> (f64, f64) {
        let size = (
            pic.width as f64 / self.scale,
            pic.height as f64 / self.scale,
        );
        if !self.dry
            && let Some(pm) = pixmap(pic, opacity)
        {
            let s = self.scale;
            self.image(&pm, ((at.0 * s).round(), (at.1 * s).round()));
        }
        size
    }

    /// Draw `pm` at pixel (`x`, `y`) (vello_cpu 0.2 takes no opacity
    /// for images: [`pixmap`] holds it).
    fn image(&mut self, pm: &Arc<Pixmap>, (x, y): (f64, f64)) {
        let (w, h) = (pm.width() as f64, pm.height() as f64);
        self.ctx.set_paint(Image {
            image: ImageSource::Pixmap(pm.clone()),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: ImageQuality::Low,
                alpha: 1.0,
            },
        });
        self.ctx.set_paint_transform(Affine::translate((x, y)));
        self.ctx.fill_rect(&Rect::new(x, y, x + w, y + h));
        self.ctx.reset_paint_transform();
    }

    /// A watermark repeated over the whole `wp` × `hp` point picture:
    /// text in rows turned 30 degrees about the middle, every other row
    /// shifted by half a step; a picture upright on a staggered grid.
    fn diagonal(
        &mut self,
        w: &Watermark<'_>,
        palette: &murmel_engine::theme::Palette,
        (wp, hp): (f64, f64),
    ) {
        let s = self.scale;
        let reach = (wp * wp + hp * hp).sqrt() / 2.0;
        match &w.mark {
            Mark::Text { text, pt, color } => {
                let text = text.replace('\n', " ");
                if text.trim().is_empty() {
                    return;
                }
                let ink = paint(color.unwrap_or(palette.text_primary), w.opacity);
                let tw = self.text_width(&text, *pt);
                let (_, cap) = self.ascent_cap(*pt);
                let (sx, sy) = (tw + 2.0 * *pt as f64, 3.0 * *pt as f64);
                let turn = Affine::translate((wp / 2.0 * s, hp / 2.0 * s))
                    * Affine::rotate(-30f64.to_radians());
                let (glyphs, _) = self.layout(&text, *pt);
                let rows = (reach / sy).ceil() as i64 + 1;
                let cols = (reach / sx).ceil() as i64 + 1;
                self.ctx.set_paint(ink);
                for r in -rows..=rows {
                    let shift = if r.rem_euclid(2) == 1 { sx / 2.0 } else { 0.0 };
                    for c in -cols..=cols {
                        let x = c as f64 * sx + shift - tw / 2.0;
                        let y = r as f64 * sy + cap / 2.0;
                        self.ctx
                            .set_transform(self.base * turn * Affine::translate((x * s, y * s)));
                        self.ctx
                            .glyph_run(&mut self.res, &self.data)
                            .font_size(*pt * s as f32)
                            .fill_glyphs(glyphs.iter().copied());
                    }
                }
                self.ctx.set_transform(self.base);
            }
            Mark::Picture(pic) => {
                let Some(pm) = pixmap(pic, w.opacity) else {
                    return;
                };
                let (pw, ph) = (pic.width as f64, pic.height as f64);
                let (sx, sy) = (1.8 * pw, 1.8 * ph);
                let (w_px, h_px) = (wp * s, hp * s);
                let mut row = 0;
                let mut y = -ph / 2.0;
                while y < h_px {
                    let mut x = if row % 2 == 1 { sx / 2.0 } else { 0.0 } - pw / 2.0;
                    while x < w_px {
                        self.image(&pm, (x.round(), y.round()));
                        x += sx;
                    }
                    y += sy;
                    row += 1;
                }
            }
        }
    }

    /// Draw (or, dry, measure) one block of the layout with its top left
    /// corner at `at`; its size in points.
    fn block(
        &mut self,
        what: What,
        at: (f64, f64),
        o: &Overlays<'_>,
        palette: &murmel_engine::theme::Palette,
    ) -> (f64, f64) {
        match what {
            What::Logo => match &o.logo {
                Some(l) => self.picture(l.picture, at, l.opacity),
                None => (0.0, 0.0),
            },
            What::Watermark => match &o.watermark {
                Some(w) => match &w.mark {
                    Mark::Picture(pic) => self.picture(pic, at, w.opacity),
                    Mark::Text { text, pt, color } => {
                        let ink = paint(color.unwrap_or(palette.text_primary), w.opacity);
                        self.lines(text, *pt, ink, None, w.at.grid().0, at)
                    }
                },
                None => (0.0, 0.0),
            },
            What::Triad => {
                if let Some(cam) = o.triad {
                    self.triad(cam, o.tokens, at);
                }
                (TRIAD_BOX, TRIAD_BOX)
            }
            What::Caption => match o.caption {
                Some(text) => self.lines(
                    text,
                    TEXT,
                    paint(palette.text_primary, 1.0),
                    Some(paint(palette.bg_panel, PANEL_ALPHA)),
                    0,
                    at,
                ),
                None => (0.0, 0.0),
            },
            What::Text(k) => match o.texts.get(k) {
                Some(t) => {
                    let ink = paint(t.color.unwrap_or(palette.text_primary), t.opacity);
                    let bg = t
                        .panel
                        .then(|| paint(palette.bg_panel, PANEL_ALPHA * t.opacity));
                    self.lines(&t.text, t.pt, ink, bg, t.at.grid().0, at)
                }
                None => (0.0, 0.0),
            },
            What::Legend => {
                // The legend and the bars of their own side by side, or
                // stacked when they lie.
                let lying = o.place.orientation == Orientation::Horizontal;
                let (mut x, mut y) = at;
                let (mut w, mut h) = (0.0f64, 0.0f64);
                let own = o
                    .own_bars
                    .iter()
                    .filter(|l| matches!(l.body, Body::Ramp(_)));
                for l in o.legend.into_iter().chain(own) {
                    let title = l.title.text(o.i18n);
                    let size = match &l.body {
                        Body::Categories(e) => {
                            self.categories(&title, e, o, palette, (x, y), lying)
                        }
                        Body::Ramp(r) => self.ramp(&title, r, palette, (x, y), lying),
                        Body::Hue => self.hue_wheel(&title, palette, (x, y)),
                    };
                    if lying {
                        w = w.max(size.0);
                        h += size.1 + LEGEND_GAP;
                        y += size.1 + LEGEND_GAP;
                    } else {
                        w += size.0 + LEGEND_GAP;
                        h = h.max(size.1);
                        x += size.0 + LEGEND_GAP;
                    }
                }
                if lying {
                    (w, (h - LEGEND_GAP).max(0.0))
                } else {
                    ((w - LEGEND_GAP).max(0.0), h)
                }
            }
        }
    }

    fn polyline(&mut self, points: &[[f64; 2]], width: f64, color: AlphaColor<Srgb>) {
        if self.dry {
            return;
        }
        let s = self.scale;
        let mut path = BezPath::new();
        for (k, q) in points.iter().enumerate() {
            if k == 0 {
                path.move_to((q[0] * s, q[1] * s));
            } else {
                path.line_to((q[0] * s, q[1] * s));
            }
        }
        self.ctx.set_stroke(
            Stroke::new(width * s)
                .with_caps(Cap::Round)
                .with_join(vello_cpu::kurbo::Join::Round),
        );
        self.ctx.set_paint(color);
        self.ctx.stroke_path(&path);
    }
}

/// `pic` as vello_cpu's premultiplied pixmap, its alpha times
/// `opacity`; `None` when its size does not fit (a picture is at most
/// `MAX_SIDE` a side, so never).
fn pixmap(pic: &Picture, opacity: f32) -> Option<Arc<Pixmap>> {
    let w = u16::try_from(pic.width).ok()?;
    let h = u16::try_from(pic.height).ok()?;
    if pic.rgba.len() != 4 * pic.width as usize * pic.height as usize || w == 0 || h == 0 {
        return None;
    }
    let k = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pre = |c: u8, a: u32| ((c as u32 * a + 127) / 255) as u8;
    let data = pic
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| {
            let a = (c[3] as u32 * k + 127) / 255;
            PremulRgba8 {
                r: pre(c[0], a),
                g: pre(c[1], a),
                b: pre(c[2], a),
                a: a as u8,
            }
        })
        .collect();
    Some(Arc::new(Pixmap::from_parts(data, w, h)))
}

/// Straight to premultiplied alpha, in sRGB (vello_cpu's pixel format).
fn premultiply(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a == 255 {
            continue;
        }
        for c in &mut px[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
}

/// Premultiplied to straight alpha, in sRGB.
fn unpremultiply(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a == 255 || a == 0 {
            continue;
        }
        for c in &mut px[..3] {
            *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Invariant: premultiplying and back keeps opaque pixels exactly and
    /// translucent ones within rounding; a fully transparent pixel stays
    /// transparent. A swapped division shows here before any picture.
    #[test]
    fn alpha_round_trip() {
        let mut px = vec![200, 100, 50, 255, 200, 100, 50, 128, 0, 0, 0, 0];
        let keep = px.clone();
        premultiply(&mut px);
        assert_eq!(&px[..4], &keep[..4]);
        unpremultiply(&mut px);
        for (a, b) in px.iter().zip(&keep) {
            assert!(a.abs_diff(*b) <= 1, "{px:?}");
        }
    }
}
