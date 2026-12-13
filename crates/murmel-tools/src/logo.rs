//! Logos of exported pictures (the maintainer's card of 2026-12-13, "PNG
//! and SVG"): a PNG read with the png crate and resampled to its width
//! in the picture, or an SVG drawn at that width by resvg (Apache-2.0 OR
//! MIT, without its text and raster-image features, so text in an SVG is
//! not drawn: convert it to paths).

use std::path::Path;

use murmel_render::overlay::Picture;

use crate::Diagnostic;

/// The largest logo file read, bytes.
pub const MAX_LOGO_BYTES: u64 = 64 * 1024 * 1024;

/// The logo at `path`, `width` pixels wide (its height keeps the file's
/// aspect, at most `max_height`); EXPORT010 when it cannot be read.
pub fn load(path: &Path, width: u32, max_height: u32) -> Result<Picture, Diagnostic> {
    let err = |why: String| Diagnostic::new("EXPORT010", format!("logo {}: {why}", path.display()));
    let len = std::fs::metadata(path)
        .map_err(|e| err(e.to_string()))?
        .len();
    if len > MAX_LOGO_BYTES {
        return Err(err(format!(
            "{len} bytes, more than the {MAX_LOGO_BYTES} a logo may have"
        )));
    }
    let bytes = std::fs::read(path).map_err(|e| err(e.to_string()))?;
    let svg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"));
    let width = width.max(1);
    if svg {
        svg_picture(&bytes, width, max_height).map_err(err)
    } else {
        let (w, h, rgba) = decode_png(&bytes).map_err(err)?;
        let height = fit_height(w, h, width, max_height);
        Ok(resample(&rgba, w, h, width, height))
    }
}

/// The height of a `w` × `h` picture drawn `width` wide, at least 1 and
/// at most `max_height`.
fn fit_height(w: u32, h: u32, width: u32, max_height: u32) -> u32 {
    let h = (h as f64 * width as f64 / w.max(1) as f64).round();
    (h as u32).clamp(1, max_height.max(1))
}

/// An SVG drawn `width` pixels wide.
fn svg_picture(bytes: &[u8], width: u32, max_height: u32) -> Result<Picture, String> {
    // Pictures the SVG names by path are not read: a logo reads its own
    // file only (the MCP server confines that one), embedded data URLs
    // still draw.
    let resolvers = resvg::usvg::Resolvers {
        image_href: resvg::usvg::ImageHrefResolver {
            resolve_data: resvg::usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default(), &resolvers)
        .map_err(|e| e.to_string())?;
    let size = tree.size();
    let k = width as f32 / size.width().max(1e-3);
    let height = fit_height(
        size.width().ceil() as u32,
        size.height().ceil() as u32,
        width,
        max_height,
    );
    let mut pm = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("{width} x {height} is no size for a logo"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(k, k),
        &mut pm.as_mut(),
    );
    // tiny-skia keeps premultiplied pixels; the overlay takes straight
    // alpha.
    let mut rgba = pm.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Ok(Picture {
        rgba,
        width,
        height,
    })
}

/// A PNG of any colour type and depth as 8-bit RGBA, straight alpha.
fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG too large".to_string())?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let n = info.width as usize * info.height as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed colours were not expanded".into()),
    };
    if rgba.len() != 4 * n {
        return Err("the PNG's rows are shorter than its size".into());
    }
    Ok((info.width, info.height, rgba))
}

/// `rgba` (`w` × `h`, straight alpha) resampled to `tw` × `th`: each
/// target pixel averages the source pixels it covers (a box filter, with
/// premultiplied alpha so transparent pixels lend no colour), or is
/// sampled bilinearly where the logo grows.
pub fn resample(rgba: &[u8], w: u32, h: u32, tw: u32, th: u32) -> Picture {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let (tw, th) = (tw.max(1) as usize, th.max(1) as usize);
    let at = |x: usize, y: usize| {
        let i = 4 * (y.min(h - 1) * w + x.min(w - 1));
        let a = rgba.get(i + 3).copied().unwrap_or(0) as f64 / 255.0;
        let c = |k: usize| rgba.get(i + k).copied().unwrap_or(0) as f64 * a;
        [c(0), c(1), c(2), a]
    };
    let (fx, fy) = (w as f64 / tw as f64, h as f64 / th as f64);
    let mut out = vec![0u8; 4 * tw * th];
    for ty in 0..th {
        for tx in 0..tw {
            let mut sum = [0.0f64; 4];
            let mut weight = 0.0;
            if fx > 1.0 || fy > 1.0 {
                // The footprint, with partial edge pixels weighed.
                let (x0, x1) = (tx as f64 * fx, (tx + 1) as f64 * fx);
                let (y0, y1) = (ty as f64 * fy, (ty + 1) as f64 * fy);
                for y in (y0.floor() as usize)..(y1.ceil() as usize).min(h) {
                    let wy = (y1.min(y as f64 + 1.0) - y0.max(y as f64)).max(0.0);
                    for x in (x0.floor() as usize)..(x1.ceil() as usize).min(w) {
                        let wx = (x1.min(x as f64 + 1.0) - x0.max(x as f64)).max(0.0);
                        let p = at(x, y);
                        for k in 0..4 {
                            sum[k] += p[k] * wx * wy;
                        }
                        weight += wx * wy;
                    }
                }
            } else {
                let sx = ((tx as f64 + 0.5) * fx - 0.5).max(0.0);
                let sy = ((ty as f64 + 0.5) * fy - 0.5).max(0.0);
                let (x, y) = (sx.floor() as usize, sy.floor() as usize);
                let (ax, ay) = (sx - x as f64, sy - y as f64);
                for (dx, dy, wgt) in [
                    (0, 0, (1.0 - ax) * (1.0 - ay)),
                    (1, 0, ax * (1.0 - ay)),
                    (0, 1, (1.0 - ax) * ay),
                    (1, 1, ax * ay),
                ] {
                    let p = at(x + dx, y + dy);
                    for k in 0..4 {
                        sum[k] += p[k] * wgt;
                    }
                    weight += wgt;
                }
            }
            let a = if weight > 0.0 { sum[3] / weight } else { 0.0 };
            let o = 4 * (ty * tw + tx);
            if a > 0.0 {
                for k in 0..3 {
                    out[o + k] = (sum[k] / weight / a).round().clamp(0.0, 255.0) as u8;
                }
            }
            out[o + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Picture {
        rgba: out,
        width: tw as u32,
        height: th as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep: a logo shrinks without dark fringes (transparent pixels lend
    /// no colour), keeps its aspect, and an SVG is drawn at the asked
    /// width with its colours and alpha. Breaks if resampling averaged
    /// straight alpha (a grey halo round every logo) or the SVG came out
    /// premultiplied; the render test draws a ready picture, not a file.
    #[test]
    fn logos_resample_and_svg_draws() {
        // 4 x 2: left half red opaque, right half transparent black.
        let mut rgba = Vec::new();
        for _ in 0..2 {
            rgba.extend([255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
        }
        let p = resample(&rgba, 4, 2, 2, 1);
        assert_eq!(p.rgba, vec![255, 0, 0, 255, 0, 0, 0, 0]);
        let q = resample(&rgba, 4, 2, 1, 1);
        assert_eq!(&q.rgba[..3], &[255, 0, 0], "no dark fringe");
        assert!(q.rgba[3].abs_diff(128) <= 1);
        assert_eq!(fit_height(400, 100, 200, 1000), 50);
        assert_eq!(fit_height(100, 400, 200, 300), 300);

        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10">
            <rect width="10" height="10" fill="#E6007E"/>
            <rect x="10" width="10" height="10" fill="#0000FF" fill-opacity="0.5"/></svg>"##;
        let pic = svg_picture(svg, 40, 1000).unwrap();
        assert_eq!((pic.width, pic.height), (40, 20));
        let px = |x: usize, y: usize| {
            let i = 4 * (y * 40 + x);
            [
                pic.rgba[i],
                pic.rgba[i + 1],
                pic.rgba[i + 2],
                pic.rgba[i + 3],
            ]
        };
        assert_eq!(px(5, 10), [0xE6, 0x00, 0x7E, 255]);
        let half = px(30, 10);
        assert!(half[2] >= 250 && half[3].abs_diff(128) <= 1, "{half:?}");
        assert!(svg_picture(b"<svg", 40, 100).is_err());
    }
}
