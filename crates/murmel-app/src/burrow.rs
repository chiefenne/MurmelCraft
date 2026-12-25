//! The marmot's burrow: the easter eggs (the maintainer's cards of
//! 2026-12-25). A secret word typed in the Search opens one; the marmot
//! in Help, About gives riddles that lead to the words. Whoever reads on
//! spoils the hunt for themselves.
//!
//! The rules (AGENTS.md, "The marmot's burrow"): an egg opens only when
//! its word is typed, never by itself; it never changes the session, a
//! file but its own list of finds, or an exported picture; it is no tool,
//! has no command, and stays out of the docs, the help and the changelog.

pub(crate) mod cow;
pub(crate) mod duck;
pub(crate) mod jump;
pub(crate) mod jump_view;
pub(crate) mod marmot;
pub(crate) mod scene;
pub(crate) mod ships;
pub(crate) mod ships_view;
pub(crate) mod visit;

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
    Jump,
    Marmot,
    Foehn,
    Snow,
    Cow,
    Duck,
}

impl Egg {
    pub const ALL: [Egg; 7] = [
        Egg::Ships,
        Egg::Jump,
        Egg::Marmot,
        Egg::Foehn,
        Egg::Snow,
        Egg::Cow,
        Egg::Duck,
    ];

    /// Its name in `burrow.toml` and in the translation keys.
    pub fn key(self) -> &'static str {
        match self {
            Egg::Ships => "ships",
            Egg::Jump => "jump",
            Egg::Marmot => "marmot",
            Egg::Foehn => "foehn",
            Egg::Snow => "snow",
            Egg::Cow => "cow",
            Egg::Duck => "duck",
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
            Egg::Jump => &[
                "bergisel",
                "bergiselschanze",
                "skispringen",
                "ski jump",
                "ski jumping",
                "vierschanzentournee",
            ],
            Egg::Marmot => &["marmot", "murmeltier", "murmele", "mankei"],
            // not the bare name of the wind: who looks for FoehnCraft
            // types it on the way
            Egg::Foehn => &["foehnsturm", "foehn storm", "suedfoehn", "south foehn"],
            Egg::Snow => &["snow", "schnee", "es schneit", "let it snow"],
            Egg::Cow => &[
                "spherical cow",
                "spherical cow in a vacuum",
                "cow",
                "kuh",
                "kugelkuh",
                "kugelfoermige kuh",
                "sphaerische kuh",
            ],
            Egg::Duck => &[
                "rubber duck",
                "duck",
                "ente",
                "gummiente",
                "badeente",
                "quietscheente",
                "quietscheentchen",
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

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Finds {
    #[serde(default)]
    found: Vec<String>,
    /// The longest jump that was stood (m).
    #[serde(default)]
    best_jump: f64,
}

/// What shows instead of the viewport.
pub enum Show {
    Ships(Box<Table>),
    Jump(Box<jump_view::Hill>),
    Cow(cow::Cow),
}

#[derive(Default)]
pub struct Burrow {
    pub show: Option<Show>,
    /// A short visit over the view as it is.
    pub(crate) visit: Option<visit::Visit>,
    /// The duck, which stays until it is thanked.
    pub(crate) duck: Option<duck::Duck>,
    /// The eggs found so far, by key, and the best jump; read when first
    /// needed.
    finds: Option<Finds>,
    /// The riddle showing in About.
    riddle: Option<Egg>,
    /// The canvas of the egg that shows, and the keys pressed for it.
    canvas: Option<egui::Id>,
    pressed: Vec<Key>,
}

fn load(dir: Option<&Path>) -> Finds {
    dir.and_then(|d| std::fs::read_to_string(d.join(FILE)).ok())
        .and_then(|t| toml::from_str::<Finds>(&t).ok())
        .unwrap_or_default()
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
    fn finds(&mut self) -> &mut Finds {
        let dir = self.session.config_dir.as_deref();
        self.burrow.finds.get_or_insert_with(|| load(dir))
    }

    /// Write the finds. A list that cannot be written only forgets them.
    fn keep_finds(&mut self) {
        let text = toml::to_string_pretty(self.finds());
        if let (Some(dir), Ok(text)) = (&self.session.config_dir, text) {
            let _ =
                std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(FILE), text));
        }
    }

    /// Open an egg and note the find.
    pub(crate) fn open_egg(&mut self, ctx: &egui::Context, egg: Egg) {
        if !self.finds().found.iter().any(|f| f == egg.key()) {
            self.finds().found.push(egg.key().into());
            self.keep_finds();
        }
        self.burrow.riddle = None;
        self.about_open = false;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        if egg == Egg::Duck {
            self.burrow.duck.get_or_insert_default();
            ctx.request_repaint();
            return;
        }
        self.close_egg();
        let short = match egg {
            Egg::Marmot => Some(visit::Kind::Marmot),
            Egg::Foehn => Some(visit::Kind::Foehn),
            Egg::Snow => Some(visit::Kind::Snow),
            Egg::Ships | Egg::Jump | Egg::Cow | Egg::Duck => None,
        };
        self.burrow.visit = short.map(|kind| visit::Visit::new(kind, seed));
        self.burrow.show = match egg {
            Egg::Ships => Some(Show::Ships(Box::new(Table::new(seed)))),
            Egg::Jump => {
                let best = self.finds().best_jump;
                Some(Show::Jump(Box::new(jump_view::Hill::new(seed, best))))
            }
            Egg::Cow => Some(Show::Cow(cow::Cow::new())),
            Egg::Marmot | Egg::Foehn | Egg::Snow | Egg::Duck => None,
        };
        ctx.request_repaint();
    }

    pub(crate) fn close_egg(&mut self) {
        self.burrow.show = None;
        self.burrow.visit = None;
        self.burrow.canvas = None;
        self.burrow.pressed.clear();
    }

    /// While an egg shows, the plain keys are its own: none may reach a
    /// command and change the view behind it. Keys with Ctrl or Alt, F
    /// keys and Tab go on as ever, and Esc closes the egg.
    pub(crate) fn egg_keys(&mut self, ctx: &egui::Context) {
        self.burrow.pressed.clear();
        if (self.burrow.visit.is_some() || self.burrow.duck.is_some())
            && self.burrow.show.is_none()
            && self.palette.is_none()
            && !ctx.text_edit_focused()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            // the weather first, then the duck
            if self.burrow.visit.take().is_none() {
                self.burrow.duck = None;
            }
        }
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
            Show::Jump(hill) => {
                hill.keys(&pressed, self.now);
                let r = hill.show(ui, rect, &self.session.tokens.burrow, &p, &self.i18n);
                if hill.best > self.finds().best_jump {
                    self.finds().best_jump = hill.best;
                    self.keep_finds();
                }
                r
            }
            Show::Cow(cow) => {
                cow.keys(&pressed, self.now);
                cow.show(ui, rect, &self.session.tokens.burrow, &self.i18n)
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
                        Show::Jump(hill) => used = self.jump_card(ui, hill),
                        Show::Cow(cow) => used = self.cow_card(ui, cow),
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
        // waves are happy with thirty pictures a second, a flight is not
        match &show {
            Show::Ships(_) | Show::Cow(_) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(33))
            }
            Show::Jump(_) => ctx.request_repaint(),
        }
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

    /// The words and numbers of the ski jump; `true` when its button was
    /// used.
    fn jump_card(&self, ui: &mut Ui, hill: &mut jump_view::Hill) -> bool {
        let p = self.palette(ui.ctx()).clone();
        ui.heading(self.i18n.tr("burrow-jump-title"));
        ui.label(hill.words(&self.i18n));
        ui.add_space(4.0);
        let j = &hill.jump;
        let wind = if j.wind < 0.0 {
            "burrow-jump-wind-behind"
        } else {
            "burrow-jump-wind-ahead"
        };
        let mut lines = vec![
            self.i18n
                .tr_args(wind, &[("wind", format!("{:.1}", j.wind.abs()).into())]),
            self.i18n.tr_args(
                "burrow-jump-speed",
                &[("speed", format!("{:.0}", j.speed() * 3.6).into())],
            ),
        ];
        if hill.best > 0.0 {
            lines.push(self.i18n.tr_args(
                "burrow-jump-best",
                &[("length", format!("{:.1}", hill.best).into())],
            ));
        }
        for l in lines {
            ui.label(RichText::new(l).small().color(color(p.text_secondary)));
        }
        let again = hill.told(self.now) && button(ui, self.i18n.tr("burrow-jump-again"), &p);
        if again {
            hill.again(self.now.to_bits());
        }
        again
    }

    /// What the model of the cow says; `true` when a button was used.
    fn cow_card(&self, ui: &mut Ui, cow: &mut cow::Cow) -> bool {
        let p = self.palette(ui.ctx()).clone();
        ui.heading(self.i18n.tr("burrow-cow-title"));
        ui.label(cow.words(&self.i18n, self.now));
        ui.add_space(4.0);
        let size = format!("{:.2}", 2.0 * cow::radius_m());
        let mut lines = vec![if cow.simple == cow::POINT {
            self.i18n.tr("burrow-cow-size-point")
        } else {
            self.i18n
                .tr_args("burrow-cow-size", &[("size", size.into())])
        }];
        lines.push(if !cow.air {
            self.i18n.tr("burrow-cow-drag-vacuum")
        } else if cow.simple == cow::POINT {
            self.i18n.tr("burrow-cow-drag-point")
        } else {
            self.i18n.tr_args(
                "burrow-cow-drag-air",
                &[("drag", format!("{:.0}", cow::drag_n()).into())],
            )
        });
        for l in lines {
            ui.label(RichText::new(l).small().color(color(p.text_secondary)));
        }
        let mut used = false;
        ui.horizontal(|ui| {
            let simpler = if cow.simple == cow::POINT {
                "burrow-cow-again"
            } else {
                "burrow-cow-simplify"
            };
            if button(ui, self.i18n.tr(simpler), &p) {
                cow.simple = (cow.simple + 1) % (cow::POINT + 1);
                used = true;
            }
            let air = if cow.air {
                "burrow-cow-pump"
            } else {
                "burrow-cow-air"
            };
            if button(ui, self.i18n.tr(air), &p) {
                cow.air = !cow.air;
                used = true;
            }
        });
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
                let found = self.finds().found.clone();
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
            .found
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
