//! Export of pictures (`export.image`): the view rendered offscreen at a
//! chosen size or scale, on a transparent background if asked, with the
//! colour legend and the axis triad drawn over it, written as PNG.
//!
//! Decided by the maintainer on cards (2026-11-24): the legend and the
//! axes are each optional, the background can be transparent, and lines,
//! legend and text grow with the scale, so a 2x picture is a sharp copy
//! of the window ("same look as on screen").

use std::path::PathBuf;

use murmel_engine::defaults::Kind;
use murmel_engine::export_look::{self, Backdrop, ExportLook};
use murmel_engine::i18n::I18n;
use murmel_engine::{Legend, Session};
use murmel_render::overlay::{self, Logo, Mark, Overlays, Picture, Placement, Watermark};
use murmel_render::{MAX_SIDE, Shoot, Trace};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::tools::{camera_json, need_view, object, parse};
use crate::{Diagnostic, Run};

/// Smallest and largest export scale (pixels per point of the window).
pub const SCALE: (f64, f64) = export_look::SCALE;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportImage {
    path: PathBuf,
}

/// A call's look laid over your defaults and the preset it names, and
/// the rest of its input for the tool's own fields.
pub struct Resolved {
    pub look: ExportLook,
    /// The input without the look's values, `preset` and `transparent`.
    pub rest: Value,
    /// Whether any layer said whether to draw the time label.
    pub time_given: bool,
    pub preset: Option<String>,
}

/// Split `input` into the look and the rest, and lay the look over the
/// layers below it: the built-in look, your defaults (`[defaults.export]`),
/// the preset named by `preset`, then the call's own values (the
/// maintainer's card of 2026-12-13). `transparent: true` is the older
/// spelling of `background: "transparent"`; `transparent: false` turns a
/// transparent default or preset back to the theme's gradient.
pub fn resolve(input: Value, s: &Session) -> Result<Resolved, Diagnostic> {
    let Value::Object(mut all) = input else {
        return Err(Diagnostic::new("TOOL002", "input must be an object"));
    };
    let preset = match all.remove("preset") {
        None | Some(Value::Null) => None,
        Some(Value::String(n)) => Some(n),
        Some(v) => {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("preset must be a preset's name, not {v}"),
            ));
        }
    };
    let transparent = match all.remove("transparent") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(b),
        Some(v) => {
            return Err(Diagnostic::new(
                "TOOL002",
                format!("transparent must be true or false, not {v}"),
            ));
        }
    };
    let mut call = Map::new();
    for k in export_look::KEYS {
        if let Some(v) = all.remove(k)
            && !v.is_null()
        {
            call.insert(k.to_string(), v);
        }
    }
    if transparent == Some(true) {
        match call.get("background").and_then(Value::as_str) {
            None | Some("transparent") => {
                call.insert("background".into(), json!("transparent"));
            }
            Some(b) => {
                return Err(Diagnostic::new(
                    "TOOL002",
                    format!("transparent: true and background: {b} disagree; give one"),
                ));
            }
        }
    }
    let empty = Map::new();
    let defaults = s.defaults.of(Kind::Export).unwrap_or(&empty);
    let chosen = match &preset {
        None => &empty,
        Some(n) => s.export_presets.get(n).ok_or_else(|| {
            let names: Vec<&str> = s.export_presets.keys().map(String::as_str).collect();
            Diagnostic::new(
                "EXPORT009",
                format!(
                    "no export preset {n}; {}",
                    if names.is_empty() {
                        "none is saved (export.preset_save)".to_string()
                    } else {
                        format!("there are {}", names.join(", "))
                    }
                ),
            )
        })?,
    };
    let time_given = [defaults, chosen, &call]
        .iter()
        .any(|l| l.contains_key("time"));
    let mut look = export_look::layered(&[defaults, chosen, &call])
        .map_err(|e| Diagnostic::new("EXPORT001", e))?;
    if transparent == Some(false) && look.transparent() && !call.contains_key("background") {
        look.background = export_look::Background::Theme;
    }
    check_pattern(&look)?;
    Ok(Resolved {
        look,
        rest: Value::Object(all),
        time_given,
        preset,
    })
}

/// EXPORT001 when `look`'s own timestamp pattern cannot be written, so
/// a picture fails before it renders and a preset never keeps it.
pub fn check_pattern(look: &ExportLook) -> Result<(), Diagnostic> {
    if look.timestamp_format == export_look::StampFormat::Custom {
        crate::picture_text::stamp(&look.timestamp_pattern, &jiff::ZonedDateTime::now())?;
    }
    Ok(())
}

/// The pixels, scale and stored resolution of the picture `look` asks
/// for with the window's `viewport`: a print size sets the pixels at its
/// dpi (300 without one), and then a point prints a point.
pub fn look_size(
    look: &ExportLook,
    viewport: [f64; 2],
) -> Result<(u32, u32, f64, Option<f64>), Diagnostic> {
    let print = look.print_pixels();
    let dpi = look.dpi.or(print.map(|_| export_look::PRINT_DPI));
    let ((w, h), sc) = match print {
        Some(px) => (
            px,
            look.scale
                .or(dpi.map(|d| (d / 72.0).clamp(SCALE.0, SCALE.1))),
        ),
        None => ((look.width, look.height), look.scale),
    };
    let (width, height, scale) =
        picture_size_max(viewport, w, h, sc, export_look::MAX_PICTURE_SIDE)?;
    Ok((width, height, scale, dpi))
}

/// The size of a picture and its scale (pixels per point): the viewport
/// times `scale` (1 by default); a width or height given sets the size
/// (the other side keeps the viewport's aspect when missing) and, without
/// a scale, the scale follows the height (the camera frames the view by
/// its height, so the legend keeps its size next to the mesh).
pub fn picture_size(
    viewport: [f64; 2],
    width: Option<u32>,
    height: Option<u32>,
    scale: Option<f64>,
) -> Result<(u32, u32, f64), Diagnostic> {
    picture_size_max(viewport, width, height, scale, MAX_SIDE)
}

/// [`picture_size`] with sides up to `max` pixels (a picture drawn in
/// tiles may pass one render's [`MAX_SIDE`]).
pub fn picture_size_max(
    viewport: [f64; 2],
    width: Option<u32>,
    height: Option<u32>,
    scale: Option<f64>,
    max: u32,
) -> Result<(u32, u32, f64), Diagnostic> {
    let [vw, vh] = [viewport[0].max(1.0), viewport[1].max(1.0)];
    if let Some(sc) = scale
        && !(SCALE.0..=SCALE.1).contains(&sc)
    {
        return Err(Diagnostic::new(
            "EXPORT001",
            format!("scale {sc} is outside {} to {}", SCALE.0, SCALE.1),
        ));
    }
    let round = |x: f64| x.round().max(1.0) as u32;
    let (w, h) = match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, round(w as f64 * vh / vw)),
        (None, Some(h)) => (round(h as f64 * vw / vh), h),
        (None, None) => {
            let sc = scale.unwrap_or(1.0);
            (round(vw * sc), round(vh * sc))
        }
    };
    if !(1..=max).contains(&w) || !(1..=max).contains(&h) {
        return Err(Diagnostic::new(
            "RENDER003",
            format!("{w} x {h} is outside 1..{max}"),
        ));
    }
    let sc = scale.unwrap_or(h as f64 / vh).clamp(SCALE.0, SCALE.1);
    Ok((w, h, sc))
}

/// The width of edges in pixels: as given, else the scale (lines never
/// get thinner than one pixel).
pub fn line_width(given: Option<f64>, scale: f64) -> Result<f64, Diagnostic> {
    let w = given.unwrap_or(scale.max(1.0));
    if (1.0..=32.0).contains(&w) {
        Ok(w)
    } else {
        Err(Diagnostic::new(
            "EXPORT001",
            format!("line width {w} is outside 1 to 32 pixels"),
        ))
    }
}

/// What an exported picture shows over the mesh, and how.
pub struct Look {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub transparent: bool,
    /// The background in place of the theme's gradient (solid or your
    /// own gradient); `None`: the theme's.
    pub backdrop: Option<Backdrop>,
    pub legend: bool,
    pub axes: bool,
    /// The time and step of the open series, bottom right.
    pub time: bool,
    /// The readout of a ride (its movies only).
    pub readout: bool,
    pub line_width: f64,
    /// Where the legend, the triad and the time sit.
    pub place: Placement,
    /// The size of the overlays, times the scale.
    pub overlay_scale: f64,
    /// The title, your texts and the timestamp ([`picture_text`]); the
    /// rest of this look is not read.
    pub words: ExportLook,
    /// The time of the export, for the timestamp and {date}.
    pub now: jiff::ZonedDateTime,
    /// The logo read at its size in this picture.
    pub logo: Option<Picture>,
    /// Each pixel the mean of k × k rendered ones.
    pub supersample: u32,
    /// Follow the light ray by ray (docs/ray-tracing.md).
    pub trace: Option<Trace>,
    /// The resolution stored in the file: the look's, else 300 for a
    /// print size.
    pub dpi: Option<f64>,
}

impl Look {
    /// The picture `look` asks for of `s` (whose theme is already the
    /// picture's): its size from the viewport, its background from the
    /// session's tokens.
    pub fn of(look: &ExportLook, s: &Session) -> Result<Look, Diagnostic> {
        let (width, height, scale, dpi) = look_size(look, s.viewport)?;
        let line_width = line_width(look.line_width, scale)?;
        let logo = match look.logo.trim() {
            "" => None,
            path => {
                let w = (look.logo_size / 100.0 * width as f64).round().max(1.0) as u32;
                Some(crate::logo::load(std::path::Path::new(path), w, height)?)
            }
        };
        let backdrop = match look.background {
            export_look::Background::Theme | export_look::Background::Transparent => None,
            _ => look.backdrop(&s.tokens, s.theme.is_dark(None)),
        };
        let trace = (look.ray_traced && !s.sight_shown()).then(|| Trace::new(look.rays));
        Ok(Look {
            width,
            height,
            scale,
            transparent: look.transparent(),
            backdrop,
            legend: look.legend,
            axes: look.axes,
            time: look.time,
            readout: false,
            line_width,
            place: placement(look),
            overlay_scale: look.overlay_scale,
            words: look.clone(),
            now: jiff::ZonedDateTime::now(),
            logo,
            // Every ray takes its own place in the pixel: nothing to sample
            // more finely. The line-of-sight image is no surface light
            // falls on and stays as it is.
            supersample: match trace {
                Some(_) => 1,
                None => look.supersample.clamp(1, 3) as u32,
            },
            trace,
            dpi,
        })
    }

    pub fn shoot(&self) -> Shoot {
        Shoot {
            width: self.width,
            height: self.height,
            transparent: self.transparent,
            line_width: self.line_width as f32,
            backdrop: self.backdrop,
            tile: None,
            trace: self.trace,
        }
    }
}

/// Draw the legend and triad `look` asks for over `rgba`.
pub fn draw_overlays(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    rgba: &mut [u8],
) -> Result<(), Diagnostic> {
    draw_overlays_tile(s, look, i18n, rgba, look.width, look.height, None)
}

/// The overlays of `look` over `rgba`, `width` × `height` pixels: the
/// part `tile` of the picture, or all of it.
pub fn draw_overlays_tile(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    rgba: &mut [u8],
    width: u32,
    height: u32,
    tile: Option<murmel_render::Tile>,
) -> Result<(), Diagnostic> {
    let legend = look.legend.then(|| Legend::of(s)).flatten();
    let own: Vec<Legend> = if look.legend {
        Legend::own_bars(s).into_iter().map(|(_, l)| l).collect()
    } else {
        Vec::new()
    };
    let caption = look.time.then(|| crate::series::caption(s, i18n)).flatten();
    let mut texts = crate::picture_text::blocks(&look.words, s, i18n, &look.now)?;
    if look.readout
        && let Some(text) = crate::ride::readout_text(s, i18n)
    {
        texts.push(crate::picture_text::note(text, export_look::Anchor::Bottom));
    }
    let w = &look.words;
    let mark_text = crate::picture_text::watermark(w, s, i18n, &look.now);
    let mark = match (&look.logo, w.watermark_logo) {
        (Some(pic), true) => Some(Mark::Picture(pic)),
        _ if !mark_text.trim().is_empty() => Some(Mark::Text {
            text: &mark_text,
            pt: w.watermark_size as f32,
            color: w.watermark_color,
        }),
        _ => None,
    };
    let watermark = mark.map(|mark| Watermark {
        mark,
        mode: w.watermark_mode,
        at: w.watermark_at,
        opacity: w.watermark_opacity as f32,
    });
    let logo = look
        .logo
        .as_ref()
        .filter(|_| !w.watermark_logo)
        .map(|picture| Logo {
            picture,
            at: w.logo_at,
            opacity: w.logo_opacity as f32,
        });
    let o = Overlays {
        legend: legend.as_ref(),
        own_bars: &own,
        triad: look.axes.then_some(&s.camera),
        caption: caption.as_deref(),
        texts: &texts,
        place: look.place,
        logo,
        watermark,
        i18n,
        tokens: &s.tokens,
        dark: s.theme.is_dark(None),
        scale: (look.scale * look.overlay_scale) as f32,
    };
    overlay::draw_tile(rgba, width, height, tile, &o)
        .map_err(|e| Diagnostic::new(e.code, e.message))
}

/// Where `look` puts the legend, the triad and the time.
pub fn placement(look: &ExportLook) -> Placement {
    Placement {
        legend: look.legend_at,
        orientation: look.legend_orientation,
        triad: look.axes_at,
        caption: look.time_at,
    }
}

pub fn i18n() -> Result<I18n, Diagnostic> {
    I18n::english().map_err(|e| Diagnostic::new("RENDER005", e))
}

pub fn export_image(input: Value, s: &mut Session) -> Run {
    let r = resolve(input, s)?;
    let i: ExportImage = parse(r.rest)?;
    need_view(s)?;
    crate::series::ensure_steps_range(s)?;
    let x = r.look;
    let i18n = i18n()?;
    let keep = s.theme;
    if let Some(t) = x.theme {
        s.theme = t;
    }
    let path = crate::picture_file::with_ext(&i.path, x.format);
    let format = crate::picture_file::format_of(&path)?;
    let made = look_size(&x, s.viewport)
        .and_then(|(w, h, _, _)| crate::picture_file::check(format, w, h, x.transparent()))
        .and_then(|_| Look::of(&x, s))
        .and_then(|look| {
            let made = crate::picture_file::write(s, &look, &i18n, &path)?;
            Ok((made, look))
        });
    s.theme = keep;
    let (made, look) = made?;
    Ok(json!({
        "files": [path],
        "format": format.key(),
        "recipe": x.recipe,
        "width": look.width,
        "height": look.height,
        "supersample": look.supersample,
        "ray_traced": look.trace.is_some(),
        "rays": look.trace.map(|t| t.samples),
        "tiles": made.tiles,
        "scale": look.scale,
        "line_width": look.line_width,
        "transparent": look.transparent,
        "background": x.background.key(),
        "preset": r.preset,
        "legend": x.legend,
        "axes": x.axes,
        "time": x.time && s.series.is_some(),
        "dpi": look.dpi,
        "adapter": made.adapter,
        "camera": camera_json(s),
    }))
}

/// The JSON schema of the look's values, shared by `export.image`,
/// `export.movie` and `export.preset_save`.
pub fn look_schema() -> Map<String, Value> {
    let v = json!({
        "width": {"type": "integer", "minimum": 1, "maximum": export_look::MAX_PICTURE_SIDE, "description": "Pixels; without it the viewport's width times the scale (or the height's aspect). Past 8192 the picture is drawn in tiles (export.image; a movie's frames stay within 8192)"},
        "height": {"type": "integer", "minimum": 1, "maximum": export_look::MAX_PICTURE_SIDE, "description": "Pixels; without it the viewport's height times the scale (or the width's aspect)"},
        "scale": {"type": "number", "minimum": SCALE.0, "maximum": SCALE.1, "description": "Pixels per point of the window: the size without width and height, and the size of lines, legend and text (default: 1, or the height over the viewport's height)"},
        "background": {"enum": ["theme", "transparent", "solid", "gradient"], "default": "theme", "description": "theme: the theme's viewport gradient; transparent: alpha 0; solid: one colour (color); gradient: your own (top, bottom, angle)"},
        "color": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$", "description": "background solid: its colour (default white)"},
        "top": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$", "description": "background gradient: the first colour (default: the theme's viewport top)"},
        "bottom": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$", "description": "background gradient: the last colour (default: the theme's viewport bottom)"},
        "angle": {"type": "number", "minimum": -360, "maximum": 360, "default": 0, "description": "background gradient: its direction in degrees, clockwise from top to bottom (90: left to right)"},
        "theme": {"enum": ["dark", "light", "system"], "description": "The picture's theme (default: the window's)"},
        "legend": {"type": "boolean", "default": true, "description": "Draw the colour legend (top left)"},
        "axes": {"type": "boolean", "default": true, "description": "Draw the axis triad (bottom left)"},
        "time": {"type": "boolean", "default": false, "description": "Draw the time and step of the open time series (bottom right); nothing without a series"},
        "dpi": {"type": "number", "minimum": 1, "maximum": 10000, "description": "Resolution stored in the file (pHYs), for print"},
        "line_width": {"type": "number", "minimum": 1, "maximum": 32, "description": "Edge width in pixels (default: the scale)"},
        "title": {"type": "string", "maxLength": export_look::MAX_TEXT, "description": "A title over the picture (empty: none); placeholders {date} {time} {datetime} {file} {field} {step} {sim_time} are filled in"},
        "title_at": anchor("Where the title sits", "top"),
        "title_size": {"type": "number", "minimum": export_look::TEXT_SIZES.0, "maximum": export_look::TEXT_SIZES.1, "default": export_look::TITLE_PT, "description": "The title's size in points (times the scale)"},
        "texts": {"type": "array", "maxItems": export_look::MAX_TEXTS, "description": "Texts of your own, each one or more lines with the same placeholders as the title", "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["text"],
            "properties": {
                "text": {"type": "string", "maxLength": export_look::MAX_TEXT},
                "at": anchor("Where the text sits", "top_left"),
                "size": {"type": "number", "minimum": export_look::TEXT_SIZES.0, "maximum": export_look::TEXT_SIZES.1, "default": export_look::TEXT_PT, "description": "Points (times the scale)"},
                "color": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$", "description": "Default: the theme's text colour"},
                "opacity": {"type": "number", "minimum": 0, "maximum": 1, "default": 1},
                "panel": {"type": "boolean", "default": true, "description": "On a panel like the legend's; false: bare text"}
            }
        }},
        "timestamp": {"type": "boolean", "default": false, "description": "Draw the date and time of the export (the computer's time zone)"},
        "timestamp_format": {"enum": ["iso", "long", "date", "custom"], "default": "iso", "description": "iso: 2026-12-13 14:05; long: 13 December 2026, 14:05; date: 2026-12-13; custom: timestamp_pattern"},
        "timestamp_pattern": {"type": "string", "maxLength": 200, "description": "timestamp_format custom: a strftime pattern such as %d.%m.%Y %H:%M"},
        "timestamp_at": anchor("Where the timestamp sits", "bottom_right"),
        "legend_at": anchor("Where the colour legend sits", "top_left"),
        "legend_orientation": {"enum": ["vertical", "horizontal"], "default": "vertical", "description": "How the colour bars run; horizontal stacks them lying"},
        "axes_at": anchor("Where the axis triad sits", "bottom_left"),
        "time_at": anchor("Where the series' time sits", "bottom_right"),
        "overlay_scale": {"type": "number", "minimum": export_look::OVERLAY_SCALE.0, "maximum": export_look::OVERLAY_SCALE.1, "default": 1, "description": "The size of legend, triad and texts, times the scale"}
    });
    let more = json!({
        "supersample": {"type": "integer", "minimum": 1, "maximum": 3, "default": 1, "description": "Each pixel the mean of k x k rendered ones, in linear light: smoother edges and thin lines"},
        "ray_traced": {"type": "boolean", "default": false, "description": "Follow the light ray by ray in place of the live picture, with the light from all sides, true reflections, shadows and the bending of light in clear bodies (docs/ray-tracing.md); takes from seconds to many minutes a picture; a movie stopped on the way goes on where it stopped when it is started again. supersample is not used then. Field colours stay those of the legend"},
        "rays": {"type": "integer", "minimum": export_look::RAYS.0, "maximum": export_look::RAYS.1, "default": export_look::RAYS_DEFAULT, "description": "ray_traced: the rays to each pixel; four times as many halve the grain and take four times as long"},
        "print_width": {"type": "number", "description": "The picture's width on paper in print_unit (1 to 2000 mm); with the dpi (300 without one) it sets the pixels in place of width and height"},
        "print_height": {"type": "number", "description": "The picture's height on paper in print_unit; without it the view's aspect"},
        "print_unit": {"enum": ["mm", "in"], "default": "mm"},
        "paper": {"enum": ["a5", "a4", "a3", "a2", "letter", "tabloid", "column", "two_columns"], "description": "A named print size in place of print_width and print_height: paper pages, or one (85 mm) or two (178 mm) journal columns wide with the view's aspect"},
        "landscape": {"type": "boolean", "default": false, "description": "paper turned, wider than high"},
        "format": {"enum": ["png", "jpeg", "tiff", "webp"], "default": "png", "description": "The file type when path has no picture extension (its extension is added); the path's own extension wins"},
        "jpeg_quality": {"type": "integer", "minimum": export_look::JPEG_QUALITY.0, "maximum": export_look::JPEG_QUALITY.1, "default": export_look::JPEG_QUALITY_DEFAULT, "description": "The quality of a .jpg picture"},
        "recipe": {"type": "boolean", "default": true, "description": "Keep the recipe (this look, the view and the mesh's file name; no paths) in the picture file, so export.restore_view can bring the view back"}
    });
    let marks = json!({
        "logo": {"type": "string", "description": "A PNG or SVG file drawn as a logo (empty: none); text in an SVG is not drawn (convert it to paths)"},
        "logo_at": anchor("Where the logo sits", "top_right"),
        "logo_size": {"type": "number", "minimum": export_look::LOGO_SIZE.0, "maximum": export_look::LOGO_SIZE.1, "default": export_look::LOGO_PCT, "description": "The logo's width, percent of the picture's width"},
        "logo_opacity": {"type": "number", "minimum": 0, "maximum": 1, "default": 1},
        "watermark": {"type": "string", "maxLength": export_look::MAX_TEXT, "description": "A watermark's text (empty: none), with the title's placeholders"},
        "watermark_logo": {"type": "boolean", "default": false, "description": "The logo is the watermark, not drawn at logo_at"},
        "watermark_mode": {"enum": ["diagonal", "corner"], "default": "diagonal", "description": "diagonal: repeated across the picture, turned 30 degrees; corner: once at watermark_at"},
        "watermark_at": anchor("watermark_mode corner: where the watermark sits", "bottom_right"),
        "watermark_size": {"type": "number", "minimum": export_look::WATERMARK_SIZES.0, "maximum": export_look::WATERMARK_SIZES.1, "default": export_look::WATERMARK_PT, "description": "The watermark text's size in points (times the scale)"},
        "watermark_opacity": {"type": "number", "minimum": 0, "maximum": 1, "default": export_look::WATERMARK_OPACITY},
        "watermark_color": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$", "description": "Default: the theme's text colour"}
    });
    let mut out = match v {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    for extra in [more, marks] {
        if let Value::Object(o) = extra {
            out.extend(o);
        }
    }
    out
}

/// The schema of an anchor field.
fn anchor(what: &str, default: &str) -> Value {
    let keys: Vec<&str> = export_look::Anchor::ALL.iter().map(|a| a.key()).collect();
    json!({"enum": keys, "default": default, "description": what})
}

/// The fields every exporting tool takes beside the look: a preset and
/// the older `transparent`.
pub fn look_extras(m: &mut Map<String, Value>) {
    m.insert(
        "preset".into(),
        json!({"type": "string", "description": "A saved export preset (export.preset_list) laid under this call's own values and over your defaults"}),
    );
    m.insert(
        "transparent".into(),
        json!({"type": "boolean", "description": "true: background transparent (older spelling); false: not transparent even if a default or preset says so"}),
    );
}

pub fn export_image_schema() -> Value {
    let mut m = look_schema();
    look_extras(&mut m);
    m.insert(
        "path".into(),
        json!({"type": "string", "description": "The picture file to write; its extension picks the type: .png, .jpg or .jpeg, .tif or .tiff, .webp (JPEG and WebP at most 16383 px a side, JPEG never transparent); without one, format's extension is added"}),
    );
    object(Value::Object(m), &["path"])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetSave {
    name: String,
    #[serde(default)]
    values: Map<String, Value>,
}

pub fn preset_save_schema() -> Value {
    object(
        json!({
            "name": {"type": "string", "minLength": 1, "maxLength": export_look::MAX_PRESET_NAME, "description": "The preset's name, such as Paper 300 dpi; a preset of this name is replaced"},
            "values": {"type": "object", "properties": look_schema(), "additionalProperties": false, "description": "The look the preset sets (export.image's size, background, overlay and print values); values left out stay as your defaults or the call say"}
        }),
        &["name"],
    )
}

/// Keep a named export look in settings.toml (the maintainer's card of
/// 2026-12-13, "Defaults + named presets").
pub fn export_preset_save(input: Value, s: &mut Session) -> Run {
    let i: PresetSave = parse(input)?;
    export_look::check_preset_name(&i.name).map_err(|e| Diagnostic::new("TOOL002", e))?;
    // Checked as a look on its own, so a preset never holds a value a
    // picture would refuse.
    let look = export_look::layered(&[&i.values]).map_err(|e| Diagnostic::new("EXPORT001", e))?;
    check_pattern(&look)?;
    let values = i
        .values
        .into_iter()
        .filter(|(_, v)| !v.is_null())
        .collect::<Map<String, Value>>();
    if !s.export_presets.contains_key(&i.name) && s.export_presets.len() >= export_look::MAX_PRESETS
    {
        return Err(Diagnostic::new(
            "TOOL002",
            format!(
                "you keep {} presets already; delete one first",
                export_look::MAX_PRESETS
            ),
        ));
    }
    let _ = look;
    s.export_presets.insert(i.name.clone(), values);
    let path = crate::tools::save_session_settings(s)?;
    Ok(json!({"name": i.name, "presets": s.export_presets, "files": [path]}))
}

pub fn preset_list_schema() -> Value {
    object(json!({}), &[])
}

/// Your export presets with the values each sets.
pub fn export_preset_list(input: Value, s: &mut Session) -> Run {
    let _: Map<String, Value> = parse(input)?;
    Ok(json!({"presets": s.export_presets}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetDelete {
    name: String,
}

pub fn preset_delete_schema() -> Value {
    object(json!({"name": {"type": "string"}}), &["name"])
}

pub fn export_preset_delete(input: Value, s: &mut Session) -> Run {
    let i: PresetDelete = parse(input)?;
    if s.export_presets.remove(&i.name).is_none() {
        return Err(Diagnostic::new(
            "EXPORT009",
            format!("no export preset {}", i.name),
        ));
    }
    let path = crate::tools::save_session_settings(s)?;
    Ok(json!({"presets": s.export_presets, "files": [path]}))
}

/// The longest side of the export window's thumbnail, and the bounds of
/// `export.preview`'s `max_side`.
pub const PREVIEW_SIDE: u32 = 320;
pub const PREVIEW_SIDES: (u32, u32) = (16, 1024);

/// A picture in memory: the preview of a look or the look at its size.
pub struct Shown {
    pub width: u32,
    pub height: u32,
    /// The size of the picture the look exports.
    pub full: [u32; 2],
    /// RGBA, straight alpha.
    pub rgba: Vec<u8>,
}

/// The picture `look` makes of `s`, drawn at most `side` pixels a side
/// (the maintainer's card of 2026-12-13, "Frame guide + thumbnail"):
/// the same view, background and overlays, everything scaled down with
/// the picture (lines, text and logo keep their share of it), so the
/// thumbnail shows where each overlay lands. A print size gives only its
/// pixels; supersampling is kept only at the full size (the clipboard's
/// copy) within one render. The theme is the look's, and the session is
/// as it was after.
pub fn picture_of(look: &ExportLook, s: &mut Session, side: u32) -> Result<Shown, Diagnostic> {
    need_view(s)?;
    let (w, h, scale, _) = look_size(look, s.viewport)?;
    let lw = line_width(look.line_width, scale)?;
    let f = (side as f64 / w.max(h) as f64).min(1.0);
    let small = |v: u32| ((v as f64 * f).round() as u32).max(1);
    let mut x = look.clone();
    x.width = Some(small(w));
    x.height = Some(small(h));
    x.scale = Some((scale * f).clamp(SCALE.0, SCALE.1));
    x.line_width = Some((lw * f).clamp(export_look::LINE_WIDTH.0, export_look::LINE_WIDTH.1));
    x.paper = None;
    x.print_width = None;
    x.print_height = None;
    x.dpi = None;
    // The window waits for this picture: never ray traced.
    x.ray_traced = false;
    if f < 1.0 || w.max(h) * x.supersample as u32 > MAX_SIDE {
        x.supersample = 1;
    }
    let i18n = i18n()?;
    let keep = s.theme;
    if let Some(t) = x.theme {
        s.theme = t;
    }
    let shot = Look::of(&x, s).and_then(|l| {
        murmel_render::with_offscreen(|o| crate::big::frame(o, s, &l, &i18n, &mut |_| true))
            .map_err(|e| Diagnostic::new(e.code, e.message))?
    });
    s.theme = keep;
    let shot = shot?;
    Ok(Shown {
        width: shot.width,
        height: shot.height,
        full: [w, h],
        rgba: shot.rgba,
    })
}

/// The look of an export call's `input` (a look's values, `preset`,
/// `transparent`), and the rest of the input.
pub fn look_of_input(input: Value, s: &Session) -> Result<(ExportLook, Value), Diagnostic> {
    let r = resolve(input, s)?;
    Ok((r.look, r.rest))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewRest {
    #[serde(default)]
    max_side: Option<u32>,
}

pub fn preview_schema() -> Value {
    let mut m = look_schema();
    look_extras(&mut m);
    m.insert(
        "max_side".into(),
        json!({"type": "integer", "minimum": PREVIEW_SIDES.0, "maximum": PREVIEW_SIDES.1, "default": PREVIEW_SIDE, "description": "The preview's longest side in pixels"}),
    );
    object(Value::Object(m), &[])
}

/// A small picture of the look export.image would make, as a PNG in
/// base64, so the look can be checked before a large export.
pub fn export_preview(input: Value, s: &mut Session) -> Run {
    let (look, rest) = look_of_input(input, s)?;
    let i: PreviewRest = parse(rest)?;
    let side = i.max_side.unwrap_or(PREVIEW_SIDE);
    if !(PREVIEW_SIDES.0..=PREVIEW_SIDES.1).contains(&side) {
        return Err(Diagnostic::new(
            "EXPORT001",
            format!(
                "max_side {side} is outside {} to {}",
                PREVIEW_SIDES.0, PREVIEW_SIDES.1
            ),
        ));
    }
    let p = picture_of(&look, s, side)?;
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, p.width, p.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let bad = |e: png::EncodingError| Diagnostic::new("RENDER004", e.to_string());
        let mut w = enc.write_header().map_err(bad)?;
        w.write_image_data(&p.rgba).map_err(bad)?;
    }
    use base64::Engine;
    Ok(json!({
        "width": p.width,
        "height": p.height,
        "picture": {"width": p.full[0], "height": p.full[1]},
        "png_base64": base64::engine::general_purpose::STANDARD.encode(&png),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreView {
    path: PathBuf,
}

pub fn restore_view_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "A PNG, JPEG, TIFF or WebP picture exported by MurmelCraft with its recipe"}}),
        &["path"],
    )
}

/// Bring back the view a picture was exported with, from the recipe in
/// its file (the maintainer's card of 2026-12-13, "Recipe + restore
/// view"), and give its look for the export windows: the logo by its
/// file name only, to be picked again.
pub fn export_restore_view(input: Value, s: &mut Session) -> Run {
    let i: RestoreView = parse(input)?;
    let r = crate::picture_file::read_recipe(&i.path)?;
    let c = &r["camera"];
    let mut set = Map::new();
    for k in [
        "target",
        "distance",
        "yaw_deg",
        "pitch_deg",
        "roll_deg",
        "projection",
        "fov_deg",
    ] {
        if !c[k].is_null() {
            set.insert(k.into(), c[k].clone());
        }
    }
    let camera = crate::tools::view_set(Value::Object(set), s)?;
    let open = s
        .mesh
        .as_ref()
        .and_then(|m| m.path.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let logo = r["look"]["logo"].as_str().filter(|l| !l.is_empty());
    Ok(json!({
        "camera": camera,
        "look": crate::picture_file::recipe_look(&r),
        "logo": logo,
        "mesh": r["mesh"],
        "same_mesh": open.is_some() && r["mesh"].as_str() == open.as_deref(),
        "pixels": r["pixels"],
        "made": r["made"],
        "program": r["program"],
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Invariant: without a size the picture is the viewport times the
    /// scale; one side given keeps the viewport's aspect; the scale of
    /// lines and legend follows the height unless given; scales and sizes
    /// out of range are refused with their codes. A change of these rules
    /// changes every exported picture's size or look.
    #[test]
    fn sizes_and_scales() {
        let vp = [1280.0, 720.0];
        assert_eq!(
            picture_size(vp, None, None, None).unwrap(),
            (1280, 720, 1.0)
        );
        assert_eq!(
            picture_size(vp, None, None, Some(2.0)).unwrap(),
            (2560, 1440, 2.0)
        );
        assert_eq!(
            picture_size(vp, Some(3840), None, None).unwrap(),
            (3840, 2160, 3.0)
        );
        assert_eq!(
            picture_size(vp, None, Some(360), None).unwrap(),
            (640, 360, 0.5)
        );
        assert_eq!(
            picture_size(vp, Some(1920), Some(1080), Some(1.0)).unwrap(),
            (1920, 1080, 1.0)
        );
        assert_eq!(
            picture_size(vp, None, None, Some(9.0)).unwrap_err().code,
            "EXPORT001"
        );
        assert_eq!(
            picture_size(vp, None, None, Some(8.0)).unwrap_err().code,
            "RENDER003"
        );
        assert_eq!(
            picture_size(vp, Some(0), Some(10), None).unwrap_err().code,
            "RENDER003"
        );
    }
}
