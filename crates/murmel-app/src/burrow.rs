//! The marmot's burrow: the easter eggs (the maintainer's cards of
//! 2026-12-25). A secret word typed in the Search opens one; the marmot
//! in Help, About gives riddles that lead to the words. Whoever reads on
//! spoils the hunt for themselves.
//!
//! The rules (AGENTS.md, "The marmot's burrow"): an egg opens only when
//! its word is typed, never by itself; it never changes the session, a
//! file but its own list of finds, or an exported picture; it is no tool,
//! has no command, and stays out of the docs, the help and the changelog.

pub(crate) mod marmot;
pub(crate) mod scene;
pub(crate) mod ships;
pub(crate) mod ships_view;

use std::path::Path;

use egui::{Key, Modifiers, RichText, Role, Sense, Ui, WidgetInfo};

use crate::app::MurmelApp;
use crate::style::color;
use ships::Phase;
use ships_view::Table;

/// The eggs in the order the riddles lead to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Egg {
    Ships,
}

impl Egg {
    pub const ALL: [Egg; 1] = [Egg::Ships];

    /// Its name in `burrow.toml` and in the translation keys.
    pub fn key(self) -> &'static str {
        match self {
            Egg::Ships => "ships",
        }
    }

    /// The words that open it, as [`plain`] writes them.
    fn words(self) -> &'static [&'static str] {
        match self {
            Egg::Ships => &[
                "schiffe versenken",
                "schiffeversenken",
                "sinking ships",
                "sink ships",
                "sink the ships",
            ],
        }
    }

    /// The egg a line typed in the Search opens.
    pub fn of(line: &str) -> Option<Egg> {
        let line = plain(line);
        Egg::ALL
            .into_iter()
            .find(|e| e.words().contains(&line.as_str()))
    }
}

/// A typed line without capitals, double spaces or umlauts.
fn plain(line: &str) -> String {
    line.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The list of finds in the settings folder.
const FILE: &str = "burrow.toml";

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Finds {
    #[serde(default)]
    found: Vec<String>,
}

/// What shows instead of the viewport.
pub enum Show {
    Ships(Box<Table>),
}

#[derive(Default)]
pub struct Burrow {
    pub show: Option<Show>,
    /// The eggs found so far, by key; read when first needed.
    found: Option<Vec<String>>,
    /// The riddle showing in About.
    riddle: Option<Egg>,
    /// The canvas of the egg that shows, and the keys pressed for it.
    canvas: Option<egui::Id>,
    pressed: Vec<Key>,
}

fn load(dir: Option<&Path>) -> Vec<String> {
    dir.and_then(|d| std::fs::read_to_string(d.join(FILE)).ok())
        .and_then(|t| toml::from_str::<Finds>(&t).ok())
        .unwrap_or_default()
        .found
}

/// A ground that runs from `top` to `bottom`.
fn backdrop(painter: &egui::Painter, r: egui::Rect, top: egui::Color32, bottom: egui::Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    painter.add(m);
}

/// A button that shows its edge, as it stands alone in the card.
fn button(ui: &mut Ui, text: String, p: &murmel_engine::theme::Palette) -> bool {
    let b = egui::Button::new(text)
        .fill(color(p.bg_raised))
        .stroke(egui::Stroke::new(1.0, color(p.line)));
    ui.add(b).clicked()
}

impl MurmelApp {
    fn finds(&mut self) -> &mut Vec<String> {
        let dir = self.session.config_dir.as_deref();
        self.burrow.found.get_or_insert_with(|| load(dir))
    }

    /// Open an egg and note the find.
    pub(crate) fn open_egg(&mut self, ctx: &egui::Context, egg: Egg) {
        if !self.finds().iter().any(|f| f == egg.key()) {
            self.finds().push(egg.key().into());
            let list = Finds {
                found: self.finds().clone(),
            };
            if let Some(dir) = &self.session.config_dir
                && let Ok(text) = toml::to_string_pretty(&list)
            {
                // a list that cannot be written only forgets the find
                let _ = std::fs::create_dir_all(dir)
                    .and_then(|()| std::fs::write(dir.join(FILE), text));
            }
        }
        self.burrow.riddle = None;
        self.about_open = false;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        self.burrow.show = Some(match egg {
            Egg::Ships => Show::Ships(Box::new(Table::new(seed))),
        });
        ctx.request_repaint();
    }

    pub(crate) fn close_egg(&mut self) {
        self.burrow.show = None;
        self.burrow.canvas = None;
        self.burrow.pressed.clear();
    }

    /// While an egg shows, the plain keys are its own: none may reach a
    /// command and change the view behind it. Keys with Ctrl or Alt, F
    /// keys and Tab go on as ever, and Esc closes the egg.
    pub(crate) fn egg_keys(&mut self, ctx: &egui::Context) {
        self.burrow.pressed.clear();
        if self.burrow.show.is_none() || self.palette.is_some() || ctx.text_edit_focused() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.close_egg();
            return;
        }
        // a button the keyboard reached keeps Enter, Space and the arrows
        let canvas = self.burrow.canvas;
        let elsewhere = ctx
            .memory(|m| m.focused())
            .is_some_and(|f| Some(f) != canvas);
        let mut taken = Vec::new();
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => {
                    let function = key.name().len() > 1
                        && key.name().starts_with('F')
                        && key.name()[1..].parse::<u8>().is_ok();
                    let of_widget = matches!(
                        key,
                        Key::Enter
                            | Key::Space
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::ArrowUp
                            | Key::ArrowDown
                    );
                    if function || *key == Key::Tab || (elsewhere && of_widget) {
                        return true;
                    }
                    taken.push(*key);
                    false
                }
                _ => true,
            });
        });
        self.burrow.pressed = taken;
    }

    /// Draw the egg where the viewport would be; `false` when none shows.
    pub(crate) fn egg_view(&mut self, ui: &mut Ui) -> bool {
        let Some(mut show) = self.burrow.show.take() else {
            return false;
        };
        let rect = ui.max_rect();
        self.viewport_rect = rect;
        self.viewport_hover = None;
        let ctx = ui.ctx().clone();
        let p = self.palette(&ctx).clone();
        let pressed = std::mem::take(&mut self.burrow.pressed);
        backdrop(
            ui.painter(),
            rect,
            color(p.viewport_top),
            color(p.viewport_bottom),
        );
        let resp = match &mut show {
            Show::Ships(table) => {
                table.keys(&pressed, self.now);
                table.show(ui, rect, &self.session.tokens.burrow, &p, &self.i18n)
            }
        };
        self.focus.viewport = Some(resp.id);
        self.focus.offer(crate::focus::Region::Viewport, &resp);
        self.burrow.canvas = Some(resp.id);
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });

        let card = egui::Frame::NONE
            .fill(color(p.bg_panel))
            .stroke(egui::Stroke::new(1.0, color(p.line)))
            .corner_radius(8)
            .inner_margin(12);
        let mut close = false;
        let mut used = false;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                rect.min + egui::vec2(16.0, 16.0),
                egui::vec2(300.0f32.min(rect.width() - 32.0), rect.height() - 32.0),
            )),
            |ui| {
                card.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match &mut show {
                        Show::Ships(table) => used = self.ships_card(ui, table),
                    }
                    ui.add_space(6.0);
                    close = button(ui, self.i18n.tr("burrow-close"), &p);
                });
            },
        );
        if used {
            // the button is done with the keys; the game has them back
            ui.memory_mut(|m| m.request_focus(resp.id));
        }
        // the waves never stand still; thirty pictures a second will do
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        if close {
            self.close_egg();
        } else {
            self.burrow.show = Some(show);
        }
        true
    }

    /// The words and buttons of Sinking ships; `true` when one was used.
    fn ships_card(&self, ui: &mut Ui, table: &mut Table) -> bool {
        let p = self.palette(ui.ctx()).clone();
        ui.heading(self.i18n.tr("burrow-ships-title"));
        ui.label(table.words(&self.i18n));
        let mut used = false;
        ui.add_space(4.0);
        match table.game.phase {
            Phase::Setup => {
                ui.horizontal(|ui| {
                    if button(ui, self.i18n.tr("burrow-ships-start"), &p) {
                        table.game.start();
                        used = true;
                    }
                    if button(ui, self.i18n.tr("burrow-ships-shuffle"), &p) {
                        table.game.shuffle();
                        used = true;
                    }
                });
            }
            Phase::Won | Phase::Lost => {
                if button(ui, self.i18n.tr("burrow-ships-again"), &p) {
                    let seed = self.now.to_bits() ^ u64::from(table.game.shots);
                    table.game = ships::Game::new(seed);
                    table.cursor = None;
                    used = true;
                }
            }
            Phase::You | Phase::Marmot => {
                for (key, fleet) in [
                    ("burrow-ships-left-marmot", &table.game.marmots),
                    ("burrow-ships-left-you", &table.game.yours),
                ] {
                    let left = fleet.afloat();
                    let list = left
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.label(
                        RichText::new(self.i18n.tr_args(
                            key,
                            &[
                                ("count", (left.len() as i64).into()),
                                ("lengths", list.into()),
                            ],
                        ))
                        .small()
                        .color(color(p.text_secondary)),
                    );
                }
            }
        }
        used
    }

    /// The marmot in About: a click gives a riddle to an egg not found
    /// yet, the next click the next riddle.
    pub(crate) fn about_marmot(&mut self, ui: &mut Ui) {
        if let Some(t) = &self.logo {
            let r = ui.add(
                egui::Image::new(t)
                    .fit_to_exact_size(egui::vec2(96.0, 96.0))
                    .sense(Sense::click()),
            );
            let name = self.i18n.tr("burrow-marmot");
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            if r.clicked() {
                let found = self.finds().clone();
                let open: Vec<Egg> = Egg::ALL
                    .into_iter()
                    .filter(|e| !found.iter().any(|f| f == e.key()))
                    .collect();
                let next = match self.burrow.riddle {
                    Some(e) => open.iter().position(|o| *o == e).map_or(0, |k| k + 1),
                    None => 0,
                };
                // with everything found it tells the first one again
                self.burrow.riddle = open
                    .get(next % open.len().max(1))
                    .copied()
                    .or(Some(Egg::ALL[0]));
            }
        }
    }

    /// The riddle under the marmot, and how many eggs are found.
    pub(crate) fn about_riddle(&mut self, ui: &mut Ui) {
        let Some(egg) = self.burrow.riddle else {
            return;
        };
        let found = self
            .finds()
            .iter()
            .filter(|f| Egg::ALL.iter().any(|e| e.key() == f.as_str()))
            .count();
        let text = if found == Egg::ALL.len() {
            self.i18n.tr("burrow-all-found")
        } else {
            self.i18n.tr(&format!("burrow-riddle-{}", egg.key()))
        };
        let p = self.palette(ui.ctx()).clone();
        ui.add_space(8.0);
        ui.label(RichText::new(text).italics());
        ui.label(
            RichText::new(self.i18n.tr_args(
                "burrow-found",
                &[
                    ("found", (found as i64).into()),
                    ("all", (Egg::ALL.len() as i64).into()),
                ],
            ))
            .small()
            .color(color(p.text_secondary)),
        );
    }
}

#[cfg(test)]
mod tests;
