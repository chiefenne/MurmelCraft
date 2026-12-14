//! The logos of the three programs (`assets/logo`, all rights with the
//! maintainer) as textures, for the Programs rows and the steps.

use egui::{ColorImage, TextureHandle, TextureOptions};

/// The programs the chat drives: tool prefix, name and logo.
pub const PROGRAMS: &[(&str, &str, &[u8])] = &[
    (
        "murmel",
        "MurmelCraft",
        include_bytes!("../../../../assets/logo/murmelcraft-256.png"),
    ),
    (
        "kofl",
        "KoflCraft",
        include_bytes!("../../../../assets/logo/koflcraft-256.png"),
    ),
    (
        "foehn",
        "FoehnCraft",
        include_bytes!("../../../../assets/logo/foehncraft-256.png"),
    ),
];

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

/// The three logos as textures, by tool prefix.
#[derive(Clone, Default)]
pub struct Logos(Vec<(&'static str, TextureHandle)>);

impl Logos {
    /// Load them once per window; a logo that does not decode is left
    /// out (its rows show no picture).
    pub fn load(ctx: &egui::Context) -> Self {
        Self(
            PROGRAMS
                .iter()
                .filter_map(|(id, _, bytes)| {
                    let img = decode(bytes).ok()?;
                    Some((
                        *id,
                        ctx.load_texture(format!("logo-{id}"), img, TextureOptions::LINEAR),
                    ))
                })
                .collect(),
        )
    }

    pub fn get(&self, prefix: &str) -> Option<&TextureHandle> {
        self.0.iter().find(|(p, _)| *p == prefix).map(|(_, t)| t)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The program a tool belongs to: its prefix when it has one of the
/// three, else `home` (the window's own program).
pub fn program_of<'a>(tool: &'a str, home: &'a str) -> &'a str {
    match tool.split_once('.') {
        Some((p, _)) if PROGRAMS.iter().any(|(id, _, _)| *id == p) => p,
        _ => home,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the three logos decode as the square pictures the rows
    /// draw, MurmelCraft's first. Breaks if a logo file is swapped for
    /// one of another format or shape.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn the_three_logos_decode() {
        assert_eq!(PROGRAMS[0].0, "murmel");
        for (id, _, bytes) in PROGRAMS {
            let img = decode(bytes).unwrap();
            assert_eq!(img.size, [256, 256], "{id}");
        }
    }

    #[test]
    fn a_tool_names_its_program() {
        assert_eq!(program_of("kofl.mesh.build", "murmel"), "kofl");
        assert_eq!(program_of("view.fit", "murmel"), "murmel");
        assert_eq!(program_of("murmel.view.fit", "ratsch"), "murmel");
    }
}
