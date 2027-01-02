//! The look of an exported picture (`export.image`, `export.movie`, the
//! clipboard copy with the export look): its size, background, overlays
//! and print resolution, one model for the window, the CLI and agents.
//!
//! Decided by the maintainer on cards (2026-12-13, thread "Build richer
//! image export options"): four backgrounds (the theme's viewport
//! gradient, transparent, a solid colour, your own two-colour gradient
//! with an angle); every value can be your default (`[defaults.export]`,
//! [`crate::defaults`]); named presets such as "Paper 300 dpi" live in
//! settings.toml (`[export_presets.<name>]`). A picture's look is laid
//! together from the built-in values, then your defaults, then a preset,
//! then what the call itself says ([`layered`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::theme::{Rgb, Theme, Tokens};

/// The rays a pixel of a ray-traced picture may have, and how many it has
/// unless set.
pub const RAYS: (u32, u32) = (1, 4096);
pub const RAYS_DEFAULT: u32 = 128;

/// Smallest and largest export scale (pixels per point of the window).
pub const SCALE: (f64, f64) = (0.25, 8.0);
/// The print resolutions a picture can store, dots per inch.
pub const DPI: (f64, f64) = (1.0, 10_000.0);
/// The widths of edge lines in exported pictures, pixels.
pub const LINE_WIDTH: (f64, f64) = (1.0, 32.0);
/// The largest side of an exported picture, pixels: past one render
/// (8192) it is drawn in tiles (the maintainer's card of 2026-12-13,
/// "Tiles up to 32768 px").
pub const MAX_PICTURE_SIDE: u32 = 32_768;
/// Supersampling: each pixel the mean of k × k rendered ones (card
/// "1x, 2x, 3x choice").
pub const SUPERSAMPLE: (u8, u8) = (1, 3);
/// The JPEG quality a picture takes, and the built-in one.
pub const JPEG_QUALITY: (u8, u8) = (1, 100);
pub const JPEG_QUALITY_DEFAULT: u8 = 90;
/// Print sizes a picture takes, millimetres.
pub const PRINT_MM: (f64, f64) = (1.0, 2000.0);
/// The resolution of a print size without a dpi.
pub const PRINT_DPI: f64 = 300.0;

/// The unit of a print size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrintUnit {
    #[default]
    Mm,
    In,
}

impl PrintUnit {
    pub fn key(self) -> &'static str {
        match self {
            PrintUnit::Mm => "mm",
            PrintUnit::In => "in",
        }
    }

    /// Millimetres in one of this unit.
    pub fn mm(self) -> f64 {
        match self {
            PrintUnit::Mm => 1.0,
            PrintUnit::In => 25.4,
        }
    }
}

/// The file types of a picture (card "PNG, JPEG, TIFF, WebP"). The
/// file's extension picks the type; this one is the export window's
/// choice and the type of a path without a picture extension.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileFormat {
    #[default]
    Png,
    Jpeg,
    Tiff,
    Webp,
}

impl FileFormat {
    pub const ALL: [FileFormat; 4] = [
        FileFormat::Png,
        FileFormat::Jpeg,
        FileFormat::Tiff,
        FileFormat::Webp,
    ];

    pub fn key(self) -> &'static str {
        match self {
            FileFormat::Png => "png",
            FileFormat::Jpeg => "jpeg",
            FileFormat::Tiff => "tiff",
            FileFormat::Webp => "webp",
        }
    }

    /// The type an extension names, any case.
    pub fn of_ext(ext: &str) -> Option<FileFormat> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "png" => FileFormat::Png,
            "jpg" | "jpeg" => FileFormat::Jpeg,
            "tif" | "tiff" => FileFormat::Tiff,
            "webp" => FileFormat::Webp,
            _ => return None,
        })
    }

    /// The type's usual extension.
    pub fn ext(self) -> &'static str {
        match self {
            FileFormat::Png => "png",
            FileFormat::Jpeg => "jpg",
            FileFormat::Tiff => "tif",
            FileFormat::Webp => "webp",
        }
    }

    /// The extensions a file chooser offers for the type.
    pub fn exts(self) -> &'static [&'static str] {
        match self {
            FileFormat::Png => &["png"],
            FileFormat::Jpeg => &["jpg", "jpeg"],
            FileFormat::Tiff => &["tif", "tiff"],
            FileFormat::Webp => &["webp"],
        }
    }

    /// The type's name for people (the same in every language).
    pub fn name(self) -> &'static str {
        match self {
            FileFormat::Png => "PNG",
            FileFormat::Jpeg => "JPEG",
            FileFormat::Tiff => "TIFF",
            FileFormat::Webp => "WebP",
        }
    }
}

/// Print sizes by name (card "Print size plus presets"): paper pages and
/// the column widths journals print figures at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A5,
    A4,
    A3,
    A2,
    Letter,
    Tabloid,
    /// One journal column, 85 mm wide (the height keeps the view's
    /// aspect).
    Column,
    /// Two journal columns, 178 mm wide.
    TwoColumns,
}

impl Paper {
    pub const ALL: [Paper; 8] = [
        Paper::A5,
        Paper::A4,
        Paper::A3,
        Paper::A2,
        Paper::Letter,
        Paper::Tabloid,
        Paper::Column,
        Paper::TwoColumns,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Paper::A5 => "a5",
            Paper::A4 => "a4",
            Paper::A3 => "a3",
            Paper::A2 => "a2",
            Paper::Letter => "letter",
            Paper::Tabloid => "tabloid",
            Paper::Column => "column",
            Paper::TwoColumns => "two_columns",
        }
    }

    /// Width and height in millimetres, portrait; a column has no
    /// height of its own.
    pub fn mm(self) -> (f64, Option<f64>) {
        match self {
            Paper::A5 => (148.0, Some(210.0)),
            Paper::A4 => (210.0, Some(297.0)),
            Paper::A3 => (297.0, Some(420.0)),
            Paper::A2 => (420.0, Some(594.0)),
            Paper::Letter => (215.9, Some(279.4)),
            Paper::Tabloid => (279.4, Some(431.8)),
            Paper::Column => (85.0, None),
            Paper::TwoColumns => (178.0, None),
        }
    }
}
/// The longest name of a preset, characters.
pub const MAX_PRESET_NAME: usize = 64;
/// The most presets settings.toml keeps.
pub const MAX_PRESETS: usize = 64;

/// What is behind the mesh in an exported picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    /// The theme's viewport gradient, as in the window.
    #[default]
    Theme,
    /// Nothing: alpha 0 where no face or line is.
    Transparent,
    /// One colour of your choice (`color`).
    Solid,
    /// Your own gradient from `top` to `bottom`, turned by `angle`.
    Gradient,
}

impl Background {
    pub const ALL: [Background; 4] = [
        Background::Theme,
        Background::Transparent,
        Background::Solid,
        Background::Gradient,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Background::Theme => "theme",
            Background::Transparent => "transparent",
            Background::Solid => "solid",
            Background::Gradient => "gradient",
        }
    }
}

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
}

fn title_size() -> f64 {
    TITLE_PT
}

fn text_size() -> f64 {
    TEXT_PT
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

/// Where an overlay sits in the picture: a corner or the middle of an
/// edge (the maintainer's card of 2026-12-13, "Anchors, legend turn,
/// size"). Overlays at one place stack away from the edge, never over
/// each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Anchor; 8] = [
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
        Anchor::Left,
        Anchor::Right,
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Anchor::TopLeft => "top_left",
            Anchor::Top => "top",
            Anchor::TopRight => "top_right",
            Anchor::Left => "left",
            Anchor::Right => "right",
            Anchor::BottomLeft => "bottom_left",
            Anchor::Bottom => "bottom",
            Anchor::BottomRight => "bottom_right",
        }
    }

    /// Where along each axis: 0 the left or top edge, 1 the middle, 2
    /// the right or bottom edge.
    pub fn grid(self) -> (u8, u8) {
        match self {
            Anchor::TopLeft => (0, 0),
            Anchor::Top => (1, 0),
            Anchor::TopRight => (2, 0),
            Anchor::Left => (0, 1),
            Anchor::Right => (2, 1),
            Anchor::BottomLeft => (0, 2),
            Anchor::Bottom => (1, 2),
            Anchor::BottomRight => (2, 2),
        }
    }
}

fn rays_default() -> u32 {
    RAYS_DEFAULT
}

fn one_u8() -> u8 {
    1
}
fn jpeg_quality() -> u8 {
    JPEG_QUALITY_DEFAULT
}

fn is_jpeg_quality(x: &u8) -> bool {
    *x == JPEG_QUALITY_DEFAULT
}

fn is_one_u8(x: &u8) -> bool {
    *x == 1
}
fn top_right() -> Anchor {
    Anchor::TopRight
}
fn logo_pct() -> f64 {
    LOGO_PCT
}
fn watermark_pt() -> f64 {
    WATERMARK_PT
}
fn watermark_opacity() -> f64 {
    WATERMARK_OPACITY
}
fn top_left() -> Anchor {
    Anchor::TopLeft
}
fn top() -> Anchor {
    Anchor::Top
}
fn bottom_left() -> Anchor {
    Anchor::BottomLeft
}
fn bottom_right() -> Anchor {
    Anchor::BottomRight
}

/// How the colour legend's bars run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Upright, high values on top (as in the window).
    #[default]
    Vertical,
    /// Lying, low values on the left: the usual layout under a figure.
    Horizontal,
}

/// How a watermark covers the picture (the maintainer's card of
/// 2026-12-13, "Corner, diagonal choice").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatermarkMode {
    /// Repeated across the picture, turned 30 degrees.
    #[default]
    Diagonal,
    /// Once, at `watermark_at`.
    Corner,
}

impl WatermarkMode {
    pub fn key(self) -> &'static str {
        match self {
            WatermarkMode::Diagonal => "diagonal",
            WatermarkMode::Corner => "corner",
        }
    }
}

/// The logo's width, percent of the picture's width.
pub const LOGO_SIZE: (f64, f64) = (1.0, 50.0);
/// The logo's default width, percent.
pub const LOGO_PCT: f64 = 12.0;
/// The watermark text's size, points.
pub const WATERMARK_SIZES: (f64, f64) = (6.0, 200.0);
/// The watermark's default size, points, and opacity.
pub const WATERMARK_PT: f64 = 48.0;
pub const WATERMARK_OPACITY: f64 = 0.15;

/// How the timestamp writes the export's date and time (the
/// maintainer's card of 2026-12-13, "Export time, formats").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StampFormat {
    /// 2026-12-13 10:24 (ISO 8601 order).
    #[default]
    Iso,
    /// 13 December 2026, 10:24.
    Long,
    /// 2026-12-13.
    Date,
    /// Your own strftime pattern (`timestamp_pattern`).
    Custom,
}

impl StampFormat {
    pub const ALL: [StampFormat; 4] = [
        StampFormat::Iso,
        StampFormat::Long,
        StampFormat::Date,
        StampFormat::Custom,
    ];

    pub fn key(self) -> &'static str {
        match self {
            StampFormat::Iso => "iso",
            StampFormat::Long => "long",
            StampFormat::Date => "date",
            StampFormat::Custom => "custom",
        }
    }

    /// The strftime pattern of this format; `custom` is `own`.
    pub fn pattern(self, own: &str) -> String {
        match self {
            StampFormat::Iso => "%Y-%m-%d %H:%M".into(),
            StampFormat::Long => "%-d %B %Y, %H:%M".into(),
            StampFormat::Date => "%Y-%m-%d".into(),
            StampFormat::Custom => own.into(),
        }
    }
}

/// A text of your own over the picture: one or more lines (placeholders
/// such as {file} or {date} filled in when the picture is made), at an
/// anchor, in a size, colour and opacity, on a panel like the legend's
/// or bare.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextItem {
    pub text: String,
    #[serde(default = "top_left")]
    pub at: Anchor,
    /// Points (at scale 1).
    #[serde(default = "text_size")]
    pub size: f64,
    /// Default: the theme's text colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    #[serde(default = "one")]
    pub opacity: f64,
    #[serde(default = "yes")]
    pub panel: bool,
}

/// The size of a title, points.
pub const TITLE_PT: f64 = 18.0;
/// The size of text lines, points (the legend's).
pub const TEXT_PT: f64 = 12.0;
/// Text sizes a picture takes, points.
pub const TEXT_SIZES: (f64, f64) = (6.0, 96.0);
/// Overlay sizes (times the window's), the card's size slider.
pub const OVERLAY_SCALE: (f64, f64) = (0.5, 3.0);
/// The most text items a picture takes, and the longest text.
pub const MAX_TEXTS: usize = 16;
pub const MAX_TEXT: usize = 2000;

fn is_zero(a: &f64) -> bool {
    *a == 0.0
}

/// The look of an exported picture. Every field is optional in JSON; a
/// value left out is the built-in one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportLook {
    /// Pixels; without it the viewport's width times the scale (or the
    /// height's aspect).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Pixels per point of the window: the size without width and
    /// height, and the size of lines, legend and text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    #[serde(default)]
    pub background: Background,
    /// The solid background (default: the `[export] solid` token, white).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// The gradient's first and last colour (default: the theme's
    /// viewport gradient).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<Rgb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Rgb>,
    /// The gradient's direction in degrees, clockwise from top to bottom
    /// (90: left to right).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// The theme of the picture (default: the window's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// The colour legend (top left).
    #[serde(default = "yes")]
    pub legend: bool,
    /// The axis triad (bottom left).
    #[serde(default = "yes")]
    pub axes: bool,
    /// The time and step of the open series (bottom right).
    #[serde(default)]
    pub time: bool,
    /// The resolution stored in the file, for print.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpi: Option<f64>,
    /// Edge width in pixels (default: the scale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_width: Option<f64>,
    /// A title (empty: none), with placeholders.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default = "top")]
    pub title_at: Anchor,
    #[serde(default = "title_size")]
    pub title_size: f64,
    /// Lines of text of your own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextItem>,
    /// The date and time of the export.
    #[serde(default)]
    pub timestamp: bool,
    #[serde(default)]
    pub timestamp_format: StampFormat,
    /// The strftime pattern of `timestamp_format: custom`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub timestamp_pattern: String,
    #[serde(default = "bottom_right")]
    pub timestamp_at: Anchor,
    /// Where the legend, the axis triad and the series' time sit.
    #[serde(default = "top_left")]
    pub legend_at: Anchor,
    #[serde(default)]
    pub legend_orientation: Orientation,
    #[serde(default = "bottom_left")]
    pub axes_at: Anchor,
    #[serde(default = "bottom_right")]
    pub time_at: Anchor,
    /// The size of every overlay, times the window's (with the scale).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub overlay_scale: f64,
    /// A logo: the PNG or SVG file it is read from (empty: none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub logo: String,
    #[serde(default = "top_right")]
    pub logo_at: Anchor,
    /// The logo's width, percent of the picture's width.
    #[serde(default = "logo_pct")]
    pub logo_size: f64,
    #[serde(default = "one")]
    pub logo_opacity: f64,
    /// A watermark's text (empty: none, unless `watermark_logo`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub watermark: String,
    /// The logo is the watermark (and is not drawn at `logo_at`).
    #[serde(default)]
    pub watermark_logo: bool,
    #[serde(default)]
    pub watermark_mode: WatermarkMode,
    #[serde(default = "bottom_right")]
    pub watermark_at: Anchor,
    #[serde(default = "watermark_pt")]
    pub watermark_size: f64,
    #[serde(default = "watermark_opacity")]
    pub watermark_opacity: f64,
    /// Default: the theme's text colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark_color: Option<Rgb>,
    /// Each pixel the mean of k × k rendered ones (1, 2 or 3).
    #[serde(default = "one_u8", skip_serializing_if = "is_one_u8")]
    pub supersample: u8,
    /// Follow the light ray by ray instead of drawing the live picture
    /// (docs/ray-tracing.md), with this many rays to a pixel.
    #[serde(default)]
    pub ray_traced: bool,
    #[serde(default = "rays_default")]
    pub rays: u32,
    /// The picture's size on paper, in `print_unit`; it sets the pixels
    /// with the dpi (300 without one) in place of width and height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print_height: Option<f64>,
    #[serde(default)]
    pub print_unit: PrintUnit,
    /// A named print size, in place of print_width and print_height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    /// The paper turned (wider than high).
    #[serde(default)]
    pub landscape: bool,
    /// The file type of a path without a picture extension, and the
    /// export window's choice.
    #[serde(default)]
    pub format: FileFormat,
    /// The quality of a JPEG picture, 1 to 100.
    #[serde(default = "jpeg_quality", skip_serializing_if = "is_jpeg_quality")]
    pub jpeg_quality: u8,
    /// Keep the recipe (the look, the view and the mesh's name) in the
    /// picture file, so the view can be restored from it.
    #[serde(default = "yes")]
    pub recipe: bool,
}

impl Default for ExportLook {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            scale: None,
            background: Background::Theme,
            color: None,
            top: None,
            bottom: None,
            angle: 0.0,
            theme: None,
            legend: true,
            axes: true,
            time: false,
            dpi: None,
            line_width: None,
            title: String::new(),
            title_at: Anchor::Top,
            title_size: TITLE_PT,
            texts: Vec::new(),
            timestamp: false,
            timestamp_format: StampFormat::Iso,
            timestamp_pattern: String::new(),
            timestamp_at: Anchor::BottomRight,
            legend_at: Anchor::TopLeft,
            legend_orientation: Orientation::Vertical,
            axes_at: Anchor::BottomLeft,
            time_at: Anchor::BottomRight,
            overlay_scale: 1.0,
            logo: String::new(),
            logo_at: Anchor::TopRight,
            logo_size: LOGO_PCT,
            logo_opacity: 1.0,
            watermark: String::new(),
            watermark_logo: false,
            watermark_mode: WatermarkMode::Diagonal,
            watermark_at: Anchor::BottomRight,
            watermark_size: WATERMARK_PT,
            watermark_opacity: WATERMARK_OPACITY,
            watermark_color: None,
            supersample: 1,
            ray_traced: false,
            rays: RAYS_DEFAULT,
            print_width: None,
            print_height: None,
            print_unit: PrintUnit::Mm,
            paper: None,
            landscape: false,
            format: FileFormat::Png,
            jpeg_quality: JPEG_QUALITY_DEFAULT,
            recipe: true,
        }
    }
}

/// The names of the values of a look, as defaults and presets keep them.
pub const KEYS: [&str; 49] = [
    "width",
    "height",
    "scale",
    "background",
    "color",
    "top",
    "bottom",
    "angle",
    "theme",
    "legend",
    "axes",
    "time",
    "dpi",
    "line_width",
    "title",
    "title_at",
    "title_size",
    "texts",
    "timestamp",
    "timestamp_format",
    "timestamp_pattern",
    "timestamp_at",
    "legend_at",
    "legend_orientation",
    "axes_at",
    "time_at",
    "overlay_scale",
    "logo",
    "logo_at",
    "logo_size",
    "logo_opacity",
    "watermark",
    "watermark_logo",
    "watermark_mode",
    "watermark_at",
    "watermark_size",
    "watermark_opacity",
    "watermark_color",
    "supersample",
    "ray_traced",
    "rays",
    "print_width",
    "print_height",
    "print_unit",
    "paper",
    "landscape",
    "format",
    "jpeg_quality",
    "recipe",
];

/// The values the export windows edit in their own sections (texts,
/// layout, logo, watermark, print size and supersampling), carried
/// together by the windows (KEYS from the title on).
pub const WORD_KEYS: [&str; 35] = [
    "title",
    "title_at",
    "title_size",
    "texts",
    "timestamp",
    "timestamp_format",
    "timestamp_pattern",
    "timestamp_at",
    "legend_at",
    "legend_orientation",
    "axes_at",
    "time_at",
    "overlay_scale",
    "logo",
    "logo_at",
    "logo_size",
    "logo_opacity",
    "watermark",
    "watermark_logo",
    "watermark_mode",
    "watermark_at",
    "watermark_size",
    "watermark_opacity",
    "watermark_color",
    "supersample",
    "ray_traced",
    "rays",
    "print_width",
    "print_height",
    "print_unit",
    "paper",
    "landscape",
    "format",
    "jpeg_quality",
    "recipe",
];

/// A background as the renderer takes it: linear colours from top to
/// bottom and the angle, or nothing (transparent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    /// Degrees, clockwise from top to bottom.
    pub angle: f32,
}

impl ExportLook {
    /// The picture's size on paper in millimetres, from `paper` or
    /// `print_width` and `print_height` (turned when `landscape`); a
    /// missing side keeps the view's aspect. `None`: no print size.
    pub fn print_mm(&self) -> Option<(Option<f64>, Option<f64>)> {
        let (w, h) = match self.paper {
            Some(p) => {
                let (w, h) = p.mm();
                (Some(w), h)
            }
            None => {
                let mm = self.print_unit.mm();
                (
                    self.print_width.map(|v| v * mm),
                    self.print_height.map(|v| v * mm),
                )
            }
        };
        if w.is_none() && h.is_none() {
            return None;
        }
        Some(match (self.landscape, w, h) {
            (true, Some(w), Some(h)) if h > w => (Some(h), Some(w)),
            _ => (w, h),
        })
    }

    /// The pixels of a print size at the picture's dpi (`PRINT_DPI`
    /// without one); `None` without a print size.
    pub fn print_pixels(&self) -> Option<(Option<u32>, Option<u32>)> {
        let (w, h) = self.print_mm()?;
        let dpi = self.dpi.unwrap_or(PRINT_DPI);
        let px = |mm: f64| (mm / 25.4 * dpi).round().max(1.0) as u32;
        Some((w.map(px), h.map(px)))
    }

    /// Whether the picture leaves the background out.
    pub fn transparent(&self) -> bool {
        self.background == Background::Transparent
    }

    /// The values out of range, as one message; `Ok` when all fit.
    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, v: Option<f64>, (lo, hi): (f64, f64)| match v {
            Some(x) if !(lo..=hi).contains(&x) || !x.is_finite() => {
                Err(format!("{name} {x} is outside {lo} to {hi}"))
            }
            _ => Ok(()),
        };
        within("scale", self.scale, SCALE)?;
        within("dpi", self.dpi, DPI)?;
        if !(SUPERSAMPLE.0..=SUPERSAMPLE.1).contains(&self.supersample) {
            return Err(format!("supersample {} is not 1, 2 or 3", self.supersample));
        }
        if !(RAYS.0..=RAYS.1).contains(&self.rays) {
            return Err(format!(
                "rays {} is outside {} to {}",
                self.rays, RAYS.0, RAYS.1
            ));
        }
        if !(JPEG_QUALITY.0..=JPEG_QUALITY.1).contains(&self.jpeg_quality) {
            return Err(format!(
                "jpeg_quality {} is outside 1 to 100",
                self.jpeg_quality
            ));
        }
        let mm = self.print_unit.mm();
        within(
            "print width (mm)",
            self.print_width.map(|v| v * mm),
            PRINT_MM,
        )?;
        within(
            "print height (mm)",
            self.print_height.map(|v| v * mm),
            PRINT_MM,
        )?;
        within("line width", self.line_width, LINE_WIDTH)?;
        within("angle", Some(self.angle), (-360.0, 360.0))?;
        within("title size", Some(self.title_size), TEXT_SIZES)?;
        within("overlay scale", Some(self.overlay_scale), OVERLAY_SCALE)?;
        if self.texts.len() > MAX_TEXTS {
            return Err(format!("at most {MAX_TEXTS} texts"));
        }
        for t in &self.texts {
            within("text size", Some(t.size), TEXT_SIZES)?;
            within("text opacity", Some(t.opacity), (0.0, 1.0))?;
        }
        if std::iter::once(&self.title)
            .chain(self.texts.iter().map(|t| &t.text))
            .chain(std::iter::once(&self.timestamp_pattern))
            .any(|t| t.chars().count() > MAX_TEXT)
        {
            return Err(format!("a text has at most {MAX_TEXT} characters"));
        }
        within("logo size", Some(self.logo_size), LOGO_SIZE)?;
        within("logo opacity", Some(self.logo_opacity), (0.0, 1.0))?;
        within("watermark size", Some(self.watermark_size), WATERMARK_SIZES)?;
        within(
            "watermark opacity",
            Some(self.watermark_opacity),
            (0.0, 1.0),
        )?;
        if self.watermark.chars().count() > MAX_TEXT || self.logo.len() > 4096 {
            return Err(format!("a text has at most {MAX_TEXT} characters"));
        }
        if self.watermark_logo && self.logo.trim().is_empty() {
            return Err("watermark_logo needs a logo file".into());
        }
        if self.timestamp_format == StampFormat::Custom && self.timestamp_pattern.trim().is_empty()
        {
            return Err(
                "timestamp_format custom needs a timestamp_pattern such as %d.%m.%Y".into(),
            );
        }
        Ok(())
    }

    /// The background the renderer draws, for a picture in the theme
    /// `dark`; `None` when transparent.
    pub fn backdrop(&self, tokens: &Tokens, dark: bool) -> Option<Backdrop> {
        let p = tokens.palette(dark);
        let (top, bottom, angle) = match self.background {
            Background::Transparent => return None,
            Background::Theme => (p.viewport_top, p.viewport_bottom, 0.0),
            Background::Solid => {
                let c = self.color.unwrap_or(tokens.export.solid);
                (c, c, 0.0)
            }
            Background::Gradient => (
                self.top.unwrap_or(p.viewport_top),
                self.bottom.unwrap_or(p.viewport_bottom),
                self.angle as f32,
            ),
        };
        Some(Backdrop {
            top: top.linear(),
            bottom: bottom.linear(),
            angle,
        })
    }
}

/// The look laid together from `layers`, lowest first (your defaults,
/// a preset, the call's own values): a value of a later layer replaces
/// the one below it. Keys that are no values of a look are refused.
pub fn layered(layers: &[&Map<String, Value>]) -> Result<ExportLook, String> {
    let mut all = Map::new();
    for l in layers {
        for (k, v) in l.iter() {
            all.insert(k.clone(), v.clone());
        }
    }
    let look: ExportLook = serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())?;
    look.check()?;
    Ok(look)
}

/// The values of `look` that differ from the built-in ones, by name.
pub fn values(look: &ExportLook) -> Map<String, Value> {
    let builtin = serde_json::to_value(ExportLook::default()).unwrap_or(Value::Null);
    let mut out = Map::new();
    if let Value::Object(o) = serde_json::to_value(look).unwrap_or(Value::Null) {
        for (k, v) in o {
            if builtin.get(&k) != Some(&v) {
                out.insert(k, v);
            }
        }
    }
    out
}

/// Your named looks (`[export_presets.<name>]` in settings.toml), each
/// the values it sets.
pub type Presets = BTreeMap<String, Map<String, Value>>;

/// Whether `name` can name a preset: 1 to [`MAX_PRESET_NAME`]
/// characters, not only spaces, no line breaks.
pub fn check_preset_name(name: &str) -> Result<(), String> {
    let n = name.chars().count();
    if name.trim().is_empty() || n > MAX_PRESET_NAME || name.chars().any(char::is_control) {
        return Err(format!(
            "a preset's name has 1 to {MAX_PRESET_NAME} characters and no line breaks"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(o) => o,
            _ => Map::new(),
        }
    }

    /// Invariant: a later layer wins key by key (defaults < preset <
    /// call), keys a look does not have are refused, and values out of
    /// range are refused with their name. Breaks if the layers were
    /// merged the wrong way round (a default would beat the call) or a
    /// typo in a preset passed silently; the export tool's tests only
    /// see the final picture.
    #[test]
    fn layers_lay_over_each_other() {
        let defaults = obj(json!({"background": "solid", "color": "#112233", "legend": false}));
        let preset = obj(json!({"color": "#445566", "dpi": 300}));
        let call = obj(json!({"legend": true}));
        let l = layered(&[&defaults, &preset, &call]).unwrap();
        assert_eq!(l.background, Background::Solid);
        assert_eq!(l.color, Rgb::parse("#445566"));
        assert_eq!(l.dpi, Some(300.0));
        assert!(l.legend);
        assert!(
            layered(&[&obj(json!({"colour": "#000000"}))])
                .unwrap_err()
                .contains("colour")
        );
        assert!(
            layered(&[&obj(json!({"scale": 9}))])
                .unwrap_err()
                .contains("scale")
        );
        assert_eq!(layered(&[]).unwrap(), ExportLook::default());
    }

    /// Invariant: the four backgrounds give the renderer what the card
    /// says: theme = the theme's viewport gradient, transparent = none,
    /// solid = one colour (white unless picked), gradient = your colours
    /// (the theme's where you picked none) with your angle; `values`
    /// keeps only what differs from the built-in look. Breaks if a mode
    /// fell back to the theme or the solid default left the token.
    #[test]
    fn backgrounds() {
        let t = Tokens::builtin().unwrap();
        let p = t.palette(true);
        let theme = ExportLook::default().backdrop(&t, true).unwrap();
        assert_eq!(theme.top, p.viewport_top.linear());
        assert_eq!(theme.bottom, p.viewport_bottom.linear());
        let clear = ExportLook {
            background: Background::Transparent,
            ..ExportLook::default()
        };
        assert!(clear.backdrop(&t, true).is_none());
        assert!(clear.transparent());
        let solid = ExportLook {
            background: Background::Solid,
            ..ExportLook::default()
        }
        .backdrop(&t, true)
        .unwrap();
        assert_eq!(solid.top, [1.0; 3]);
        assert_eq!(solid.bottom, [1.0; 3]);
        let red = Rgb([255, 0, 0]);
        let grad = ExportLook {
            background: Background::Gradient,
            top: Some(red),
            angle: 90.0,
            ..ExportLook::default()
        };
        let g = grad.backdrop(&t, false).unwrap();
        assert_eq!(g.top, red.linear());
        assert_eq!(g.bottom, t.palette(false).viewport_bottom.linear());
        assert_eq!(g.angle, 90.0);
        let v = values(&grad);
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v["background"], json!("gradient"));
        assert!(values(&ExportLook::default()).is_empty());
        for k in v.keys() {
            assert!(KEYS.contains(&k.as_str()));
        }
    }

    /// Invariant: every value of a look has its name in [`KEYS`] (the
    /// names defaults and presets can keep), so a new field cannot be
    /// left out of "Save as default". Breaks when a field is added to
    /// ExportLook without its key.
    #[test]
    fn keys_name_every_value() {
        let full = ExportLook {
            width: Some(1),
            height: Some(1),
            scale: Some(1.0),
            color: Some(Rgb([0; 3])),
            top: Some(Rgb([0; 3])),
            bottom: Some(Rgb([0; 3])),
            angle: 1.0,
            theme: Some(Theme::Light),
            dpi: Some(1.0),
            line_width: Some(1.0),
            title: "t".into(),
            texts: vec![TextItem {
                text: "x".into(),
                at: Anchor::Top,
                size: TEXT_PT,
                color: None,
                opacity: 1.0,
                panel: true,
            }],
            timestamp_pattern: "%Y".into(),
            overlay_scale: 2.0,
            logo: "logo.svg".into(),
            watermark: "DRAFT".into(),
            watermark_color: Some(Rgb([255, 0, 0])),
            supersample: 2,
            print_width: Some(85.0),
            print_height: Some(60.0),
            paper: Some(Paper::A4),
            jpeg_quality: 75,
            ..ExportLook::default()
        };
        let v = serde_json::to_value(&full).unwrap();
        let names: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let mut want = KEYS.to_vec();
        want.sort_unstable();
        let mut got = names.clone();
        got.sort_unstable();
        assert_eq!(got, want);
    }

    /// Invariant: the overlay values are checked as the card bounds
    /// them: text and title sizes 6 to 96 points, opacity 0 to 1, the
    /// overlay size 0.5 to 3, a custom timestamp needs its pattern; the
    /// four stamp formats write the patterns the docs name. Breaks if a
    /// bad text reached the renderer or a format changed its pattern.
    #[test]
    fn overlay_values() {
        let ok = layered(&[&obj(json!({
            "title": "{file}", "title_at": "bottom", "legend_at": "right",
            "legend_orientation": "horizontal", "timestamp": true,
            "texts": [{"text": "a\nb", "at": "top_right", "size": 20, "opacity": 0.5}]
        }))])
        .unwrap();
        assert_eq!(ok.legend_at, Anchor::Right);
        assert_eq!(ok.texts[0].at, Anchor::TopRight);
        assert!(ok.texts[0].panel);
        for bad in [
            json!({"title_size": 2}),
            json!({"overlay_scale": 5}),
            json!({"texts": [{"text": "x", "opacity": 2}]}),
            json!({"timestamp_format": "custom"}),
            json!({"legend_at": "middle"}),
        ] {
            assert!(layered(&[&obj(bad.clone())]).is_err(), "{bad}");
        }
        assert_eq!(StampFormat::Iso.pattern(""), "%Y-%m-%d %H:%M");
        assert_eq!(StampFormat::Custom.pattern("%d.%m."), "%d.%m.");
    }

    /// Invariant: preset names are 1 to 64 characters without line
    /// breaks and not blank. Breaks if a blank or multi-line name could
    /// be written as a TOML table key the window cannot show.
    #[test]
    fn preset_names() {
        assert!(check_preset_name("Paper 300 dpi").is_ok());
        assert!(check_preset_name("  ").is_err());
        assert!(check_preset_name("a\nb").is_err());
        assert!(check_preset_name(&"x".repeat(65)).is_err());
    }

    /// Invariant: the logo and watermark values are bounded as the cards
    /// have them (logo 1 to 50 % of the width, opacities 0 to 1,
    /// watermark 6 to 200 points) and the logo as watermark needs a logo
    /// file. Breaks if a preset could keep a logo of 0 % or a watermark
    /// the picture would refuse; the tool test reads pictures, not bounds.
    #[test]
    fn logo_and_watermark_values() {
        let ok = |m: Value| layered(&[m.as_object().unwrap()]);
        assert!(ok(json!({"logo": "a.png", "logo_size": 20, "watermark": "DRAFT", "watermark_mode": "corner"})).is_ok());
        assert!(ok(json!({"logo_size": 0.5})).is_err());
        assert!(ok(json!({"logo_opacity": 1.5})).is_err());
        assert!(ok(json!({"watermark_size": 300})).is_err());
        assert!(ok(json!({"watermark_logo": true})).is_err());
        assert!(ok(json!({"watermark_mode": "tiled"})).is_err());
        let d = ExportLook::default();
        assert_eq!(
            (d.watermark_mode, d.watermark_opacity, d.logo_at),
            (WatermarkMode::Diagonal, WATERMARK_OPACITY, Anchor::TopRight)
        );
    }

    /// Invariant: print sizes turn into pixels at the dpi (300 without
    /// one): A4 at 100 dpi is 827 x 1169, turned when landscape; a
    /// journal column is 85 mm wide with no height; inches count 25.4
    /// mm; supersampling is 1 to 3. Breaks if a paper size or the inch
    /// were wrong or landscape kept portrait; the tool test checks one
    /// picture's file.
    #[test]
    fn print_sizes_and_supersampling() {
        let look = |m: Value| layered(&[m.as_object().unwrap()]).unwrap();
        assert_eq!(
            look(json!({"paper": "a4", "dpi": 100})).print_pixels(),
            Some((Some(827), Some(1169)))
        );
        assert_eq!(
            look(json!({"paper": "a4", "dpi": 100, "landscape": true})).print_pixels(),
            Some((Some(1169), Some(827)))
        );
        assert_eq!(
            look(json!({"paper": "column"})).print_pixels(),
            Some((Some(1004), None))
        );
        assert_eq!(
            look(json!({"print_width": 2, "print_unit": "in", "dpi": 150})).print_pixels(),
            Some((Some(300), None))
        );
        assert_eq!(look(json!({})).print_pixels(), None);
        let bad = |m: Value| layered(&[m.as_object().unwrap()]).is_err();
        assert!(bad(json!({"supersample": 4})));
        assert!(bad(json!({"supersample": 0})));
        assert!(bad(json!({"print_width": 0.5})));
        assert!(bad(json!({"print_width": 100, "print_unit": "in"})));
        assert!(bad(json!({"paper": "b5"})));
    }
}
