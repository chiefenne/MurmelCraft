//! The logos of the three programs (`assets/logo`, all rights with the
//! maintainer), as textures; MurmelCraft's is also the window's icon.

use egui::{ColorImage, TextureHandle, TextureOptions};

/// The programs the chat drives: tool prefix, name and logo.
pub const PROGRAMS: &[(&str, &str, &[u8])] = &[
    (
        "murmel",
        "MurmelCraft",
        include_bytes!("../../../assets/logo/murmelcraft-256.png"),
    ),
    (
        "kofl",
        "KoflCraft",
        include_bytes!("../../../assets/logo/koflcraft-256.png"),
    ),
    (
        "foehn",
        "FoehnCraft",
        include_bytes!("../../../assets/logo/foehncraft-256.png"),
    ),
];

/// MurmelCraft's logo as the window's icon (task bar, Dock, title bar).
pub fn icon() -> Option<egui::IconData> {
    let img = decode(PROGRAMS[0].2).ok()?;
    Some(egui::IconData {
        width: u32::try_from(img.size[0]).ok()?,
        height: u32::try_from(img.size[1]).ok()?,
        rgba: img
            .pixels
            .iter()
            .flat_map(|c| c.to_srgba_unmultiplied())
            .collect(),
    })
}

/// A PNG as an egui image (8-bit RGBA or RGB).
pub fn decode(bytes: &[u8]) -> Result<ColorImage, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("png too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let size = [info.width as usize, info.height as usize];
    let px = &buf[..info.buffer_size()];
    Ok(match info.color_type {
        png::ColorType::Rgba => ColorImage::from_rgba_unmultiplied(size, px),
        png::ColorType::Rgb => ColorImage::from_rgb(size, px),
        _ => return Err(format!("unexpected PNG colour type {:?}", info.color_type)),
    })
}

/// The three logos as textures, in the order of [`PROGRAMS`].
pub fn load(ctx: &egui::Context) -> Result<Vec<TextureHandle>, String> {
    PROGRAMS
        .iter()
        .map(|(id, _, bytes)| Ok(ctx.load_texture(*id, decode(bytes)?, TextureOptions::LINEAR)))
        .collect()
}

#[cfg(test)]
mod tests {
    /// Invariant: the three logos decode as the square pictures the top
    /// row draws, MurmelCraft's first. Breaks if a logo file is swapped
    /// for one of another format or shape.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn the_three_logos_decode() {
        for (_, name, bytes) in super::PROGRAMS {
            let img = super::decode(bytes).unwrap();
            assert_eq!(img.size[0], img.size[1], "{name}");
        }
        assert!(super::icon().is_some());
        assert_eq!(super::PROGRAMS[0].1, "MurmelCraft");
    }
}
