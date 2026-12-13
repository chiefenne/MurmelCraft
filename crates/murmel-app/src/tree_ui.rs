//! The look of the model tree (the maintainer's cards of 2026-12-08):
//! three groups (Model, Results, Inspect) under faintly tinted header
//! bands with a coloured edge, sections with an icon, a count and a +
//! button that holds their add actions, rows with a type icon, the eye
//! on the left and the selection across the whole row, and a row height
//! people choose (compact, normal, roomy). Glyphs are painted, never put
//! in a name (docs/accessibility.md).

use egui::collapsing_header::CollapsingState;
use egui::{
    Align, Align2, Color32, FontId, Layout, Rect, Role, Sense, Shape, Ui, WidgetInfo, vec2,
};
use murmel_engine::theme::Palette;

use crate::style::{SEMIBOLD, color, icon};

/// The colours and the row height the tree draws with.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub raised: Color32,
    pub chip: Color32,
    pub row: f32,
}

impl Look {
    pub fn new(p: &Palette, row: f32) -> Self {
        Self {
            text: color(p.text_primary),
            dim: color(p.text_secondary),
            accent: color(p.accent),
            raised: color(p.bg_raised),
            chip: color(p.bg_app),
            row,
        }
    }
}

/// The three groups of the tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Group {
    Model,
    Results,
    Inspect,
}

impl Group {
    /// The translation key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Group::Model => "tree-group-model",
            Group::Results => "tree-group-results",
            Group::Inspect => "tree-group-inspect",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Group::Model => icon::BOX,
            Group::Results => icon::CHART_AREA,
            Group::Inspect => icon::CROSSHAIR,
        }
    }

    /// Its colour (icons, the band's edge) and the tint of its band.
    pub fn colours(self, p: &Palette) -> (Color32, Color32) {
        let (mark, band) = match self {
            Group::Model => (p.group_model, p.group_model_band),
            Group::Results => (p.group_results, p.group_results_band),
            Group::Inspect => (p.group_inspect, p.group_inspect_band),
        };
        (color(mark), color(band))
    }
}

/// The row heights of Settings (points): compact, normal, roomy.
pub(crate) fn row_height(density: murmel_engine::settings::TreeRows) -> f32 {
    use murmel_engine::settings::TreeRows;
    match density {
        TreeRows::Compact => 22.0,
        TreeRows::Normal => 26.0,
        TreeRows::Roomy => 32.0,
    }
}

const BAND: f32 = 30.0;
const PLUS: f32 = 22.0;

/// The whole width of the panel at the height of `rect`, so bands and
/// selections reach both edges whatever the margins.
fn full(ui: &Ui, rect: Rect) -> Rect {
    Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.y_range())
}

fn paint_glyph(ui: &Ui, at: egui::Pos2, glyph: &str, size: f32, c: Color32) {
    ui.painter().text(
        at,
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(size, egui::FontFamily::Name(crate::style::ICONS.into())),
        c,
    );
}

/// The + of a header in `rect`: one entry acts at once (its name and tip
/// are the entry's), more open a menu (`name` is then "Add to …").
/// Returns whether the single entry was clicked.
fn plus_button(ui: &mut Ui, rect: Rect, look: &Look, plus: Plus<'_>) -> bool {
    let b = ui.put(
        rect,
        egui::Button::new(
            egui::RichText::new(icon::PLUS)
                .family(egui::FontFamily::Name(crate::style::ICONS.into()))
                .size(15.0)
                .color(look.dim),
        )
        .frame(false)
        .min_size(vec2(PLUS, PLUS)),
    );
    match plus {
        Plus::Act { name, tip } => {
            let b = b.on_hover_text(&tip);
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            b.clicked()
        }
        Plus::Menu { name, add } => {
            let b = b.on_hover_text(&name);
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            egui::Popup::menu(&b).show(add);
            false
        }
    }
}

/// What a header's + does.
pub(crate) enum Plus<'a> {
    /// One action: the button is named and tipped as it.
    Act { name: String, tip: String },
    /// A menu of actions.
    Menu {
        name: String,
        add: &'a mut dyn FnMut(&mut Ui),
    },
}

/// A group: its header band (chevron, icon, name, maybe a +) and, while
/// open, its body. Returns whether a single-action + was clicked.
pub(crate) fn group(
    ui: &mut Ui,
    look: &Look,
    p: &Palette,
    g: Group,
    title: &str,
    plus: Option<Plus<'_>>,
    body: impl FnOnce(&mut Ui),
) -> bool {
    let (mark, band) = g.colours(p);
    let id = ui.make_persistent_id(("tree-group", g.key()));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    ui.add_space(4.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), BAND), Sense::click());
    let whole = full(ui, rect);
    ui.painter().rect_filled(whole, 0.0, band);
    ui.painter().rect_filled(
        Rect::from_min_size(whole.min, vec2(3.0, whole.height())),
        0.0,
        mark,
    );
    let y = rect.center().y;
    let chevron = if state.is_open() {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    paint_glyph(
        ui,
        egui::pos2(rect.left() + 8.0, y),
        chevron,
        13.0,
        look.dim,
    );
    paint_glyph(ui, egui::pos2(rect.left() + 27.0, y), g.glyph(), 14.0, mark);
    ui.painter().text(
        egui::pos2(rect.left() + 42.0, y),
        Align2::LEFT_CENTER,
        title.to_uppercase(),
        FontId::new(12.0, egui::FontFamily::Name(SEMIBOLD.into())),
        look.text,
    );
    let name = title.to_string();
    resp.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, name.clone()));
    if resp.clicked() {
        state.toggle(ui);
    }
    let mut acted = false;
    if let Some(plus) = plus {
        let r = Rect::from_center_size(egui::pos2(rect.right() - PLUS / 2.0, y), vec2(PLUS, PLUS));
        acted = plus_button(ui, r, look, plus);
    }
    state.show_body_unindented(ui, |ui| {
        ui.add_space(2.0);
        body(ui);
    });
    acted
}

/// A section: its header (chevron, icon, name, count, +) and, while
/// open, its rows indented under a guide line. A section without rows
/// shows its header alone, its name dimmed. Returns the header's response
/// and whether a single-action + was clicked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn section(
    ui: &mut Ui,
    look: &Look,
    salt: &str,
    title: &str,
    glyph: &str,
    mark: Color32,
    count: usize,
    plus: Option<Plus<'_>>,
    body: impl FnOnce(&mut Ui),
) -> (egui::Response, bool) {
    let id = ui.make_persistent_id(("tree-section", salt));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let empty = count == 0;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), look.row.max(24.0)),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter().rect_filled(full(ui, rect), 0.0, look.raised);
    }
    let y = rect.center().y;
    if !empty {
        let chevron = if state.is_open() {
            icon::CHEVRON_DOWN
        } else {
            icon::CHEVRON_RIGHT
        };
        paint_glyph(
            ui,
            egui::pos2(rect.left() + 8.0, y),
            chevron,
            13.0,
            look.dim,
        );
    }
    paint_glyph(ui, egui::pos2(rect.left() + 27.0, y), glyph, 14.0, mark);
    let font = if empty {
        FontId::proportional(13.0)
    } else {
        FontId::new(13.0, egui::FontFamily::Name(SEMIBOLD.into()))
    };
    ui.painter().text(
        egui::pos2(rect.left() + 42.0, y),
        Align2::LEFT_CENTER,
        title,
        font,
        if empty { look.dim } else { look.text },
    );
    // the count in a chip, left of the +
    if !empty {
        let text = count.to_string();
        let galley = ui
            .painter()
            .layout_no_wrap(text, FontId::monospace(11.0), look.dim);
        let w = galley.size().x + 10.0;
        let chip = Rect::from_center_size(
            egui::pos2(rect.right() - PLUS - 6.0 - w / 2.0, y),
            vec2(w, 16.0),
        );
        ui.painter().rect_filled(chip, 8.0, look.chip);
        ui.painter()
            .galley(chip.center() - galley.size() / 2.0, galley, look.dim);
    }
    let name = title.to_string();
    resp.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, name.clone()));
    if resp.clicked() && !empty {
        state.toggle(ui);
    }
    let mut acted = false;
    if let Some(plus) = plus {
        let r = Rect::from_center_size(egui::pos2(rect.right() - PLUS / 2.0, y), vec2(PLUS, PLUS));
        acted = plus_button(ui, r, look, plus);
    }
    if !empty {
        state.show_body_indented(&resp, ui, body);
    } else {
        state.store(ui.ctx());
    }
    (resp, acted)
}

/// A row of the tree, `look.row` high: the whole width tinted when
/// selected (with the accent's edge) or hovered; `add` lays its content
/// out left to right, centred.
pub(crate) fn row<R>(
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
            add(ui)
        },
    );
    tint(ui, look, bg, r.response.rect, selected);
    r.inner
}

/// [`row`] for content that learns whether its item is selected while it
/// lays out: it sets `*selected`, and the row is tinted after.
pub(crate) fn row_with<R>(
    ui: &mut Ui,
    look: &Look,
    add: impl FnOnce(&mut Ui, &mut bool) -> R,
) -> R {
    let mut selected = false;
    let bg = ui.painter().add(Shape::Noop);
    let w = ui.available_width();
    let r = ui.allocate_ui_with_layout(
        vec2(w, look.row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(w, look.row));
            add(ui, &mut selected)
        },
    );
    tint(ui, look, bg, r.response.rect, selected);
    r.inner
}

/// [`row_with`] whose right-click menu opens anywhere on the row (the
/// eye, the icon, the name or the empty room after it; the maintainer
/// found nothing on a right-click beside a slice's name, 2026-12-13).
/// `menu` fills the menu and returns what was picked, if anything; `id`
/// tells the row's menu from the others' and must stay the same from
/// frame to frame.
pub(crate) fn menu_row<R, M>(
    ui: &mut Ui,
    look: &Look,
    id: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut Ui, &mut bool) -> R,
    menu: impl FnOnce(&mut Ui) -> Option<M>,
) -> (R, Option<M>) {
    let mut selected = false;
    let bg = ui.painter().add(Shape::Noop);
    let w = ui.available_width();
    let r = ui.allocate_ui_with_layout(
        vec2(w, look.row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(w, look.row));
            add(ui, &mut selected)
        },
    );
    let rect = r.response.rect;
    tint(ui, look, bg, rect, selected);
    let open =
        ui.rect_contains_pointer(full(ui, rect)) && ui.input(|i| i.pointer.secondary_clicked());
    let mut picked = None;
    egui::Popup::menu(&r.response)
        .id(ui.scope_id().with(("row-menu", id)))
        .open_memory(open.then_some(egui::SetOpenCommand::Bool(true)))
        .at_pointer_fixed()
        .show(|ui| picked = menu(ui));
    (r.inner, picked)
}

fn tint(ui: &Ui, look: &Look, bg: egui::layers::ShapeIdx, rect: Rect, selected: bool) {
    let whole = full(ui, rect);
    if selected {
        ui.painter().set(
            bg,
            Shape::rect_filled(whole, 0.0, look.accent.gamma_multiply(0.24)),
        );
        ui.painter().rect_filled(
            Rect::from_min_size(whole.min, vec2(3.0, whole.height())),
            0.0,
            look.accent,
        );
    } else if ui.rect_contains_pointer(whole) {
        ui.painter()
            .set(bg, Shape::rect_filled(whole, 0.0, look.raised));
    }
}

/// The type icon of a row, painted (or the room for one, so names line
/// up).
pub(crate) fn glyph(ui: &mut Ui, look: &Look, glyph: Option<&str>) {
    let (_, rect) = ui.allocate_space(vec2(16.0, 16.0));
    if let Some(g) = glyph {
        paint_glyph(ui, rect.center(), g, 14.0, look.dim);
    }
}

/// A row's name: a click selects, a double-click fits; the caller names
/// it for the accessibility tree (with its selected state).
pub(crate) fn name(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(egui::Button::new(text).frame(false))
}

/// The tree's spacing for rows of height `row`.
pub(crate) fn spacing(ui: &mut Ui, row: f32) {
    let s = ui.spacing_mut();
    s.item_spacing.y = 0.0;
    s.interact_size.y = (row - 4.0).min(28.0);
    s.button_padding = vec2(4.0, 1.0);
    s.indent = 22.0;
}
