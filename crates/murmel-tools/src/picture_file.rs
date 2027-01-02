//! Picture files (the maintainer's cards of 2026-12-13, "PNG, JPEG, TIFF,
//! WebP" and "Recipe + restore view"). The file's extension picks the
//! format. PNG and TIFF are written band by band, so they take every size
//! up to 32768 px a side; JPEG and WebP are put together in memory and
//! take at most 16383 px a side (WebP's own limit). Each keeps the
//! picture's recipe (the look, the view and the mesh's file name) unless
//! the look says `recipe: false`: PNG in an iTXt chunk, TIFF in its
//! ImageDescription, JPEG in COM segments, WebP in its XMP. Paths are
//! never kept, only file names.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, Write};
use std::path::Path;

use murmel_engine::Session;
use murmel_engine::export_look;
use murmel_engine::i18n::I18n;
use serde_json::{Map, Value, json};

use crate::Diagnostic;
use crate::big::{BAND, Made, TILE, bands, pieces};
use crate::export::Look;

/// The iTXt keyword of a PNG's recipe.
pub const PNG_KEY: &str = "murmelcraft-recipe";
/// The `format` of a recipe.
pub const RECIPE: &str = "murmelcraft.picture-recipe";
/// The longest side of a JPEG or WebP picture (WebP's limit; JPEG's is
/// larger, but the picture is held in memory whole).
pub const MAX_IN_MEMORY: u32 = 16383;
/// The XMP name space of the recipe in a WebP.
const XMP_NS: &str = "https://murmelcraft.org/ns/picture/1.0/";

pub use murmel_engine::export_look::FileFormat as Format;

/// The type the extension of `path` names (EXPORT001 for another).
pub fn format_of(path: &Path) -> Result<Format, Diagnostic> {
    path.extension()
        .and_then(|e| Format::of_ext(&e.to_string_lossy()))
        .ok_or_else(|| {
            Diagnostic::new(
                "EXPORT001",
                format!(
                    "{} is no picture file this export writes; end the name in .png, .jpg, .tif or .webp",
                    path.display()
                ),
            )
        })
}

/// `path` with `format`'s extension added when it has no picture
/// extension of its own (a.png stays a.png, a and a.v2 become a.tif and
/// a.v2.tif for TIFF).
pub fn with_ext(path: &Path, format: Format) -> std::path::PathBuf {
    if format_of(path).is_ok() {
        return path.to_path_buf();
    }
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(format.ext());
    s.into()
}

/// EXPORT001 when a `width` × `height` picture, `transparent` or not,
/// cannot be written as `format`; checked before anything is drawn.
pub fn check(format: Format, width: u32, height: u32, transparent: bool) -> Result<(), Diagnostic> {
    if format == Format::Jpeg && transparent {
        return Err(Diagnostic::new(
            "EXPORT001",
            "a JPEG has no transparency; choose another background, or PNG, TIFF or WebP",
        ));
    }
    if matches!(format, Format::Jpeg | Format::Webp)
        && (width > MAX_IN_MEMORY || height > MAX_IN_MEMORY)
    {
        return Err(Diagnostic::new(
            "EXPORT001",
            format!(
                "a {} picture takes at most {MAX_IN_MEMORY} px a side, not {width} x {height}; PNG and TIFF take up to {} px",
                format.name(),
                export_look::MAX_PICTURE_SIDE
            ),
        ));
    }
    Ok(())
}

/// The recipe of `look` of `s`: what made the picture, so its view and
/// look can be restored. File names only, never paths.
pub fn recipe(s: &Session, look: &Look) -> Value {
    let name = |p: &str| {
        Path::new(p)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let mut values = export_look::values(&look.words);
    if let Some(Value::String(l)) = values.get("logo").cloned() {
        values.insert("logo".into(), json!(name(&l)));
    }
    let c = &s.camera;
    json!({
        "format": RECIPE,
        "version": 1,
        "program": format!("MurmelCraft {}", env!("CARGO_PKG_VERSION")),
        "made": jiff::fmt::strtime::format("%Y-%m-%dT%H:%M:%S%:z", &look.now).unwrap_or_default(),
        "mesh": s.mesh.as_ref().and_then(|m| m.path.file_name()).map(|n| n.to_string_lossy().into_owned()),
        "pixels": [look.width, look.height],
        "look": values,
        "camera": {
            "target": c.target,
            "distance": c.distance,
            "yaw_deg": c.yaw_deg,
            "pitch_deg": c.pitch_deg,
            "roll_deg": c.roll_deg,
            "projection": c.projection,
            "fov_deg": c.fov_deg,
        },
    })
}

/// Draw `look` of `s` and write it to `path` in the format its extension
/// names.
pub fn write(s: &Session, look: &Look, i18n: &I18n, path: &Path) -> Result<Made, Diagnostic> {
    if look.trace.is_none() {
        return write_in(s, look, i18n, path, TILE, BAND);
    }
    // A ray-traced picture can take minutes and be stopped: it is made
    // beside the file and takes its place only when it is whole.
    let format = format_of(path)?;
    let mut part = path.as_os_str().to_owned();
    part.push(".part.");
    part.push(format.ext());
    let part = std::path::PathBuf::from(part);
    let made = write_in(s, look, i18n, &part, TILE, BAND).and_then(|made| {
        std::fs::rename(&part, path)
            .map_err(|e| Diagnostic::new("RENDER004", format!("{}: {e}", path.display())))?;
        Ok(made)
    });
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made
}

/// [`write`] in tiles at most `tile` wide and bands of `band` rows (tests
/// make them small).
pub fn write_in(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    path: &Path,
    tile: u32,
    band: u32,
) -> Result<Made, Diagnostic> {
    let format = format_of(path)?;
    check(format, look.width, look.height, look.transparent)?;
    let recipe = look.words.recipe.then(|| recipe(s, look).to_string());
    let io = |e: &dyn std::fmt::Display| {
        Diagnostic::new("RENDER004", format!("{}: {e}", path.display()))
    };
    let file = File::create(path).map_err(|e| io(&e))?;
    let out = BufWriter::new(file);
    // Rays see past the picture's rim by themselves.
    let p = pieces(look, tile, band, s.clear_bodies() && look.trace.is_none());
    let made = match format {
        Format::Png => {
            let mut enc = png::Encoder::new(out, look.width, look.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
            if let Some(d) = dpi(look) {
                let ppm = (d / 0.0254).round() as u32;
                enc.set_pixel_dims(Some(png::PixelDimensions {
                    xppu: ppm,
                    yppu: ppm,
                    unit: png::Unit::Meter,
                }));
            }
            if let Some(r) = &recipe {
                enc.add_itxt_chunk(PNG_KEY.into(), r.clone())
                    .map_err(|e| io(&e))?;
            }
            let mut writer = enc.write_header().map_err(|e| io(&e))?;
            let mut stream = writer.stream_writer().map_err(|e| io(&e))?;
            let made = bands(s, look, i18n, p, |rgba, _| {
                stream.write_all(rgba).map_err(|e| io(&e))
            })?;
            stream.finish().map_err(|e| io(&e))?;
            made
        }
        Format::Tiff => tiff_write(s, look, i18n, p, out, recipe.as_deref()).map_err(|e| io(&e))?,
        Format::Jpeg | Format::Webp => {
            let (w, h) = (look.width as usize, look.height as usize);
            let channels = if format == Format::Jpeg { 3 } else { 4 };
            let mut all = Vec::with_capacity(channels * w * h);
            let made = bands(s, look, i18n, p, |rgba, _| {
                if channels == 4 {
                    all.extend_from_slice(rgba);
                } else {
                    all.extend(
                        rgba.as_chunks::<4>()
                            .0
                            .iter()
                            .flat_map(|px| [px[0], px[1], px[2]]),
                    );
                }
                Ok(())
            })?;
            let bytes = if format == Format::Jpeg {
                jpeg_bytes(&all, look, recipe.as_deref()).map_err(|e| io(&e))?
            } else {
                webp_bytes(&all, look, recipe.as_deref()).map_err(|e| io(&e))?
            };
            let mut out = out;
            out.write_all(&bytes).map_err(|e| io(&e))?;
            out.flush().map_err(|e| io(&e))?;
            made
        }
    };
    Ok(made)
}

/// The dots per inch the file keeps, if any.
fn dpi(look: &Look) -> Option<f64> {
    look.dpi.filter(|d| d.is_finite() && *d > 0.0)
}

type Error = Box<dyn std::error::Error>;

/// A TIFF written strip by strip, one strip a band, each compressed
/// with Deflate after horizontal differencing (Predictor 2); RGB when
/// the picture is opaque, RGBA with unassociated alpha when transparent.
fn tiff_write<W: Write + Seek>(
    s: &Session,
    look: &Look,
    i18n: &I18n,
    p: crate::big::Pieces,
    out: W,
    recipe: Option<&str>,
) -> Result<Made, Error> {
    use tiff::encoder::{Rational, TiffEncoder};
    use tiff::tags::{ResolutionUnit, Tag};
    let channels: usize = if look.transparent { 4 } else { 3 };
    let w = look.width as usize;
    let mut enc = TiffEncoder::new(out)?;
    let mut dir = enc.image_directory()?;
    let mut offsets: Vec<u32> = Vec::new();
    let mut counts: Vec<u32> = Vec::new();
    let mut failed: Option<Error> = None;
    let made = bands(s, look, i18n, p, |rgba, _| {
        let mut px: Vec<u8> = if channels == 4 {
            rgba.to_vec()
        } else {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|c| [c[0], c[1], c[2]])
                .collect()
        };
        for row in px.chunks_exact_mut(channels * w) {
            for i in (channels..row.len()).rev() {
                row[i] = row[i].wrapping_sub(row[i - channels]);
            }
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let packed = z.write_all(&px).and_then(|_| z.finish());
        let step = packed.map_err(Error::from).and_then(|packed| {
            let at = dir.write_data(&packed[..])?;
            let fits = at
                .checked_add(packed.len() as u64)
                .is_some_and(|end| end <= u32::MAX as u64);
            if !fits {
                return Err("the picture is too large for a TIFF file (4 GB); write a PNG".into());
            }
            offsets.push(at as u32);
            counts.push(packed.len() as u32);
            Ok(())
        });
        if let Err(e) = step {
            let message = e.to_string();
            failed = Some(e);
            return Err(Diagnostic::new("RENDER004", message));
        }
        Ok(())
    });
    if let Some(e) = failed {
        return Err(e);
    }
    let made = made.map_err(|d| d.message)?;
    dir.write_tag(Tag::ImageWidth, look.width)?;
    dir.write_tag(Tag::ImageLength, look.height)?;
    dir.write_tag(Tag::BitsPerSample, &vec![8u16; channels][..])?;
    dir.write_tag(Tag::Compression, 8u16)?;
    dir.write_tag(Tag::PhotometricInterpretation, 2u16)?;
    dir.write_tag(Tag::SamplesPerPixel, channels as u16)?;
    dir.write_tag(Tag::RowsPerStrip, p.rows)?;
    dir.write_tag(Tag::PlanarConfiguration, 1u16)?;
    dir.write_tag(Tag::Predictor, 2u16)?;
    if channels == 4 {
        dir.write_tag(Tag::ExtraSamples, 2u16)?;
    }
    dir.write_tag(Tag::StripOffsets, &offsets[..])?;
    dir.write_tag(Tag::StripByteCounts, &counts[..])?;
    let (n, d) = match dpi(look) {
        Some(x) => ((x * 100.0).round() as u32, 100),
        None => (72, 1),
    };
    dir.write_tag(Tag::XResolution, Rational { n, d })?;
    dir.write_tag(Tag::YResolution, Rational { n, d })?;
    dir.write_tag(Tag::ResolutionUnit, ResolutionUnit::Inch.to_u16())?;
    let software = format!("MurmelCraft {}", env!("CARGO_PKG_VERSION"));
    dir.write_tag(Tag::Software, software.as_str())?;
    if let Some(r) = recipe {
        // TIFF text is 7-bit ASCII; other characters are escaped in the
        // JSON so the recipe reads back the same.
        dir.write_tag(Tag::ImageDescription, ascii_json(r).as_str())?;
    }
    dir.finish()?;
    Ok(made)
}

/// `json` with every character past ASCII written as a \u escape (still
/// the same JSON).
fn ascii_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for u in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

/// A JPEG of `rgb` with the dpi in its JFIF header and the recipe in COM
/// segments right after it.
fn jpeg_bytes(rgb: &[u8], look: &Look, recipe: Option<&str>) -> Result<Vec<u8>, Error> {
    use image::codecs::jpeg::{JpegEncoder, PixelDensity};
    let mut buf = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, look.words.jpeg_quality.clamp(1, 100));
    if let Some(d) = dpi(look) {
        enc.set_pixel_density(PixelDensity::dpi(d.round().clamp(1.0, 65535.0) as u16));
    }
    enc.encode(rgb, look.width, look.height, image::ExtendedColorType::Rgb8)?;
    let Some(r) = recipe else { return Ok(buf) };
    // After SOI and the JFIF APP0 segment, where readers look first.
    let mut at = 2;
    if buf.get(2..4) == Some(&[0xFF, 0xE0]) {
        at = 4 + u16::from_be_bytes([buf[4], buf[5]]) as usize;
    }
    let mut com = Vec::new();
    for part in r.as_bytes().chunks(65533) {
        com.extend_from_slice(&[0xFF, 0xFE]);
        com.extend_from_slice(&((part.len() + 2) as u16).to_be_bytes());
        com.extend_from_slice(part);
    }
    buf.splice(at..at, com);
    Ok(buf)
}

/// A lossless WebP of `rgba` with the recipe in its XMP.
fn webp_bytes(rgba: &[u8], look: &Look, recipe: Option<&str>) -> Result<Vec<u8>, Error> {
    let mut buf = Vec::new();
    let mut enc = image_webp::WebPEncoder::new(&mut buf);
    if let Some(r) = recipe {
        enc.set_xmp_metadata(xmp(r).into_bytes());
    }
    enc.encode(rgba, look.width, look.height, image_webp::ColorType::Rgba8)?;
    Ok(buf)
}

/// An XMP packet holding `recipe` as the text of murmel:recipe.
fn xmp(recipe: &str) -> String {
    let text = recipe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:murmel=\"{XMP_NS}\"><murmel:recipe>{text}</murmel:recipe>\
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"r\"?>"
    )
}

/// The recipe kept in the picture at `path` (PNG, TIFF, JPEG or WebP, by
/// its first bytes): EXPORT011 when it holds none, RENDER004 when the
/// file cannot be read.
pub fn read_recipe(path: &Path) -> Result<Value, Diagnostic> {
    let io = |e: &dyn std::fmt::Display| {
        Diagnostic::new("RENDER004", format!("{}: {e}", path.display()))
    };
    let mut f = File::open(path).map_err(|e| io(&e))?;
    let mut head = [0u8; 12];
    let n = f.read(&mut head).map_err(|e| io(&e))?;
    let head = &head[..n];
    f.rewind().map_err(|e| io(&e))?;
    let text: Option<String> = if head.starts_with(b"\x89PNG") {
        let reader = png::Decoder::new(BufReader::new(f))
            .read_info()
            .map_err(|e| io(&e))?;
        reader
            .info()
            .utf8_text
            .iter()
            .find(|t| t.keyword == PNG_KEY)
            .and_then(|t| t.get_text().ok())
    } else if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        let mut d = tiff::decoder::Decoder::new(BufReader::new(f)).map_err(|e| io(&e))?;
        d.get_tag_ascii_string(tiff::tags::Tag::ImageDescription)
            .ok()
    } else if head.starts_with(&[0xFF, 0xD8]) {
        let mut all = Vec::new();
        f.take(64 << 20).read_to_end(&mut all).map_err(|e| io(&e))?;
        jpeg_comments(&all)
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        let mut all = Vec::new();
        f.take(1 << 30).read_to_end(&mut all).map_err(|e| io(&e))?;
        webp_xmp(&all).and_then(|x| xmp_recipe(&x))
    } else {
        return Err(Diagnostic::new(
            "EXPORT011",
            format!("{} is no PNG, JPEG, TIFF or WebP picture", path.display()),
        ));
    };
    let none = || {
        Diagnostic::new(
            "EXPORT011",
            format!("{} holds no MurmelCraft recipe", path.display()),
        )
    };
    let v: Value = text
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(none)?;
    if v["format"] != RECIPE {
        return Err(none());
    }
    Ok(v)
}

/// The COM segments of a JPEG before its first scan, joined.
fn jpeg_comments(b: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    let mut i = 2;
    while i + 4 <= b.len() && b[i] == 0xFF {
        let marker = b[i + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        let end = (i + 2 + len).min(b.len());
        if marker == 0xFE && len >= 2 {
            out.extend_from_slice(&b[i + 4..end]);
        }
        i = end;
    }
    (!out.is_empty()).then(|| String::from_utf8_lossy(&out).into_owned())
}

/// The XMP chunk of a WebP.
fn webp_xmp(b: &[u8]) -> Option<String> {
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let end = (i + 8).checked_add(len)?.min(b.len());
        if id == b"XMP " {
            return Some(String::from_utf8_lossy(&b[i + 8..end]).into_owned());
        }
        i = end + (len & 1);
    }
    None
}

/// The text of murmel:recipe in an XMP packet.
fn xmp_recipe(x: &str) -> Option<String> {
    let start = x.find("<murmel:recipe>")? + "<murmel:recipe>".len();
    let end = x[start..].find("</murmel:recipe>")? + start;
    Some(
        x[start..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// The look a recipe keeps, ready for the export windows and tools: its
/// values without the logo (a file name only; pick the file again).
pub fn recipe_look(recipe: &Value) -> Map<String, Value> {
    let mut look: Map<String, Value> = recipe["look"]
        .as_object()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _)| export_look::KEYS.contains(&k.as_str()))
        .collect();
    look.remove("logo");
    look.remove("watermark_logo");
    // Only values a look takes; a newer program's other keys are left out.
    if export_look::layered(&[&look]).is_err() {
        look.retain(|k, v| {
            let one: Map<String, Value> = [(k.clone(), v.clone())].into_iter().collect();
            export_look::layered(&[&one]).is_ok()
        });
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep: the recipe survives each carrier byte for byte: a JPEG's COM
    /// segments (split past 65533 bytes and joined again), a WebP's XMP
    /// with < > & in the text, and TIFF's ASCII escaping of ä and 😀.
    /// Breaks if a carrier truncated, mis-escaped or lost a split
    /// segment; the tool test writes and reads small recipes only.
    #[test]
    fn recipes_read_back_from_each_carrier() {
        let long = format!(
            "{{\"format\":\"{RECIPE}\",\"t\":\"{}\"}}",
            "x<&>ä".repeat(30000)
        );
        let mut jpeg = vec![0xFF, 0xD8];
        for part in long.as_bytes().chunks(65533) {
            jpeg.extend_from_slice(&[0xFF, 0xFE]);
            jpeg.extend_from_slice(&((part.len() + 2) as u16).to_be_bytes());
            jpeg.extend_from_slice(part);
        }
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0, 2]);
        assert_eq!(jpeg_comments(&jpeg).as_deref(), Some(long.as_str()));
        let x = xmp(&long);
        let mut webp = b"RIFF\0\0\0\0WEBP".to_vec();
        webp.extend_from_slice(b"XMP ");
        webp.extend_from_slice(&(x.len() as u32).to_le_bytes());
        webp.extend_from_slice(x.as_bytes());
        assert_eq!(
            webp_xmp(&webp).and_then(|x| xmp_recipe(&x)),
            Some(long.clone())
        );
        let s = "{\"a\":\"ä😀\"}";
        let v: Value = serde_json::from_str(&ascii_json(s)).unwrap();
        assert!(ascii_json(s).is_ascii());
        assert_eq!(v["a"], "ä😀");
    }
}
