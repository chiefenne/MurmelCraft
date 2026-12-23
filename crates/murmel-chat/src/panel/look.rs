//! The look of the chat (the maintainer's cards of 2026-12-09): the model
//! tree's tinted header bands with a coloured edge, type icons, rows of
//! one height with the selection across the whole row. Glyphs are
//! painted or named apart, never part of a control's name.

use egui::{
    Align, Align2, Color32, FontFamily, FontId, Layout, Rect, Response, RichText, Role, Sense,
    Shape, Ui, Visuals, WidgetInfo, vec2,
};

/// The font family of the Lucide glyphs; the window binds it (both
/// windows do in their `style::fonts`).
pub const ICONS: &str = "icons";
/// The semibold text family the window binds.
pub const SEMIBOLD: &str = "semibold";

/// Lucide glyphs (lucide-static 0.460.0, `assets/icons/lucide-subset.ttf`).
pub mod icon {
    pub const CHEVRON_DOWN: &str = "\u{E071}";
    pub const CHEVRON_RIGHT: &str = "\u{E073}";
    pub const PLUS: &str = "\u{E141}";
    pub const SETTINGS: &str = "\u{E158}";
    pub const FOLDER_OPEN: &str = "\u{E247}";
    pub const FOLDER: &str = "\u{E0DC}";
    pub const FILE: &str = "\u{E0C4}";
    pub const MESSAGE_SQUARE: &str = "\u{E11B}";
    pub const MESSAGES_SQUARE: &str = "\u{E412}";
    pub const PAPERCLIP: &str = "\u{E131}";
    pub const PANEL_LEFT_CLOSE: &str = "\u{E21C}";
    pub const PANEL_LEFT_OPEN: &str = "\u{E21D}";
    pub const SQUARE_PEN: &str = "\u{E176}";
    pub const EXTERNAL_LINK: &str = "\u{E0BD}";
    pub const PANEL_RIGHT: &str = "\u{E436}";
    pub const ARROW_UP: &str = "\u{E04E}";
    pub const SPARKLES: &str = "\u{E417}";
    pub const SHIELD_QUESTION: &str = "\u{E413}";
    pub const X: &str = "\u{E1B2}";
    pub const BLOCKS: &str = "\u{E4FF}";
    pub const FOLDER_TREE: &str = "\u{E340}";
    pub const SUN: &str = "\u{E17C}";
    pub const MOON: &str = "\u{E122}";
    pub const GLOBE: &str = "\u{E0EB}";
    pub const SQUARE: &str = "\u{E16B}";
}

/// The colours and the row height the chat draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    /// The ground of the conversation.
    pub panel: Color32,
    /// The ground of the side panel and of the message box.
    pub side: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// The bands of the side panel: the colour of the edge and icon, and
    /// the faint tint of the band (the tree's group colours).
    pub chats: (Color32, Color32),
    pub files: (Color32, Color32),
    pub programs: (Color32, Color32),
    /// The height of a row, in points (the tree's: 22, 26 or 32).
    pub row: f32,
}

/// The colours a window takes from its design tokens (no colour is
/// written in this crate): the tree's three group colours, each with its
/// band tint, and the colour of "all is well".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub ok: Color32,
    pub chats: (Color32, Color32),
    pub files: (Color32, Color32),
    pub programs: (Color32, Color32),
}

impl Look {
    /// The look that goes with the window's theme: its own colours, and
    /// the tokens' group colours for the bands.
    pub fn of(v: &Visuals, bands: Bands) -> Self {
        Self {
            text: v.text_color(),
            dim: v.widgets.noninteractive.fg_stroke.color,
            faint: v.weak_text_color(),
            accent: v.selection.stroke.color,
            panel: v.panel_fill,
            side: v.extreme_bg_color,
            raised: v.faint_bg_color,
            line: v.widgets.noninteractive.bg_stroke.color,
            ok: bands.ok,
            warn: v.warn_fg_color,
            bad: v.error_fg_color,
            chats: bands.chats,
            files: bands.files,
            programs: bands.programs,
            row: 26.0,
        }
    }

    /// The fill of your own lines and of a selected row.
    pub fn tint(&self) -> Color32 {
        self.accent.gamma_multiply(0.24)
    }
}

pub(super) fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICONS.into()))
}

/// Write the text of `ui` and what it holds `factor` times as large.
pub(super) fn scale_text(ui: &mut Ui, factor: f32) {
    if (factor - 1.0).abs() > f32::EPSILON {
        for f in ui.style_mut().text_styles.values_mut() {
            f.size *= factor;
        }
    }
}

pub(super) fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub(super) fn paint_glyph(ui: &Ui, at: egui::Pos2, glyph: &str, size: f32, c: Color32) {
    ui.painter()
        .text(at, Align2::CENTER_CENTER, glyph, icons(size), c);
}

/// A glyph in the flow of a row (16 points wide).
pub(super) fn glyph(ui: &mut Ui, glyph: &str, size: f32, c: Color32) {
    let (_, rect) = ui.allocate_space(vec2(16.0, 16.0));
    paint_glyph(ui, rect.center(), glyph, size, c);
}

/// A dot for a state; hollow for "not yet" and "refused".
pub(super) fn dot(ui: &mut Ui, c: Color32, hollow: bool) {
    let (_, rect) = ui.allocate_space(vec2(10.0, 10.0));
    if hollow {
        ui.painter()
            .circle_stroke(rect.center(), 3.5, egui::Stroke::new(1.5, c));
    } else {
        ui.painter().circle_filled(rect.center(), 4.0, c);
    }
}

/// A button that shows only a glyph: `name` is what a screen reader
/// says and the tip shows.
pub(super) fn icon_button(ui: &mut Ui, look: &Look, glyph: &str, name: &str) -> Response {
    let r = ui
        .add(
            egui::Button::new(RichText::new(glyph).font(icons(16.0)).color(look.dim))
                .frame(false)
                .min_size(vec2(26.0, 26.0)),
        )
        .on_hover_text(name);
    let n = name.to_string();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, n.clone()));
    r
}

/// The whole width of the clip at the height of `rect`.
pub(super) fn full(ui: &Ui, rect: Rect) -> Rect {
    Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.y_range())
}

/// A header band of the side panel: chevron, icon, name in capitals and
/// room for a + at the right. Returns the band's response (a click
/// folds) and the rectangle for the +.
pub(super) fn band(
    ui: &mut Ui,
    look: &Look,
    colours: (Color32, Color32),
    glyph: &str,
    title: &str,
    open: bool,
) -> (Response, Rect) {
    let (mark, tint) = colours;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let whole = full(ui, rect);
    ui.painter().rect_filled(whole, 0.0, tint);
    ui.painter().rect_filled(
        Rect::from_min_size(whole.min, vec2(3.0, whole.height())),
        0.0,
        mark,
    );
    let y = rect.center().y;
    let chevron = if open {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    paint_glyph(
        ui,
        egui::pos2(rect.left() + 14.0, y),
        chevron,
        13.0,
        look.dim,
    );
    paint_glyph(ui, egui::pos2(rect.left() + 33.0, y), glyph, 14.0, mark);
    ui.painter().text(
        egui::pos2(rect.left() + 48.0, y),
        Align2::LEFT_CENTER,
        title.to_uppercase(),
        semibold(12.0),
        look.text,
    );
    let name = title.to_string();
    resp.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, name.clone()));
    let plus = Rect::from_center_size(egui::pos2(rect.right() - 17.0, y), vec2(24.0, 24.0));
    (resp, plus)
}

/// A row, `look.row` high: the whole width tinted when selected (with
/// the accent's edge) or under the pointer; `add` lays its content out
/// left to right, centred.
pub(super) fn row<R>(
    ui: &mut Ui,
    look: &Look,
    selected: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let bg = ui.painter().add(Shape::Noop);
    let w = ui.available_width();
    let r = ui.allocate_ui_with_layout(
        vec2(w, look.row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(w, look.row));
            ui.add_space(12.0);
            add(ui)
        },
    );
    let whole = full(ui, r.response.rect);
    if selected {
        ui.painter()
            .set(bg, Shape::rect_filled(whole, 0.0, look.tint()));
        ui.painter().rect_filled(
            Rect::from_min_size(whole.min, vec2(3.0, whole.height())),
            0.0,
            look.accent,
        );
    } else if ui.rect_contains_pointer(whole) {
        ui.painter()
            .set(bg, Shape::rect_filled(whole, 0.0, look.raised));
    }
    r.inner
}

/// A child of `ui` that fills `rect` (top down) and may not draw
/// outside it.
pub(super) fn child<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let mut c = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    let r = add(&mut c);
    (r, c.min_rect())
}
