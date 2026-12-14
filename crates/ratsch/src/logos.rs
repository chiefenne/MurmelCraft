//! MurmelCraft's logo as the window's icon; the three programs' logos
//! are the chat panel's (`murmel_chat::panel::logos`).

use murmel_chat::panel::logos::{PROGRAMS, decode};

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
