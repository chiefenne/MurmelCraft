//! The side panel: Chats, Folders and files, and Programs under the
//! tree's header bands, and Settings at its foot.

use std::path::Path;

use egui::{Align, Key, Layout, Rect, RichText, Role, ScrollArea, TextEdit, Ui, WidgetInfo, vec2};

use super::look::{self, Look, icon};
use super::{Action, PanelState, Tone, View};
use crate::conversation::Conversation;

/// The height of the foot (Settings and the fold button).
const FOOT: f32 = 34.0;

/// Whether the band `salt` is open (kept while the window runs).
fn open(ui: &Ui, salt: &str) -> bool {
    let id = egui::Id::unique(("murmel-chat-band", salt));
    ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true)
}

fn toggle(ui: &Ui, salt: &str) {
    let id = egui::Id::unique(("murmel-chat-band", salt));
    let now = open(ui, salt);
    ui.data_mut(|d| d.insert_temp(id, !now));
}

/// A name in a row: text you can click, at the left, cut with an
/// ellipsis when the row is too narrow.
fn name_button(ui: &mut Ui, text: RichText) -> egui::Response {
    ui.add(
        egui::Label::new(text)
            .truncate()
            .selectable(false)
            .sense(egui::Sense::click()),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The last part of a path, for a row; the whole path is its tip.
fn short(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    )
}

/// A size for people: 412 MB, 3.2 GB.
pub(super) fn size_words(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u + 1 < UNITS.len() {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 || v >= 100.0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// The files below a folder, counted up to `cap` (a library may hold
/// millions: the row must not wait for them).
fn count_files(dir: &Path, cap: usize) -> (usize, bool) {
    let mut n = 0;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(e.path()),
                Ok(_) => n += 1,
                Err(_) => {}
            }
            if n >= cap {
                return (n, true);
            }
        }
    }
    (n, false)
}

/// What a row says about a path: a file's size, a folder's files.
fn describe(path: &Path, file: bool, tr: &dyn Fn(&str) -> String) -> String {
    if file {
        return std::fs::metadata(path).map_or_else(|_| tr("chat-gone"), |m| size_words(m.len()));
    }
    if !path.is_dir() {
        return tr("chat-gone");
    }
    let (n, more) = count_files(path, 5000);
    format!("{n}{} {}", if more { "+" } else { "" }, tr("chat-files"))
}

pub(super) fn show(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    over: bool,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    let whole = ui.max_rect();
    ui.painter().rect_filled(whole, 0.0, look.side);
    let foot = Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - FOOT), whole.max);
    let body = Rect::from_min_max(whole.min, foot.right_top());
    look::child(ui, body, |ui| {
        ScrollArea::vertical()
            .id_salt("murmel-chat-side")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().button_padding = vec2(4.0, 1.0);
                ui.spacing_mut().interact_size.y = (look.row - 4.0).min(28.0);
                chats(ui, conv, state, look, tr, over, out);
                files(ui, conv, state, view, tr, out);
                programs(ui, view, tr);
                if state.settings_open {
                    settings(ui, conv, state, view, tr, out);
                }
                ui.add_space(8.0);
            });
    });
    ui.painter().hline(
        foot.x_range(),
        foot.top(),
        egui::Stroke::new(1.0, look.line),
    );
    look::child(ui, foot, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_height(FOOT);
            ui.add_space(6.0);
            let fold = look::icon_button(ui, look, icon::PANEL_LEFT_CLOSE, &tr("chat-side-hide"));
            if fold.clicked() {
                if over {
                    state.side_open = false;
                } else {
                    state.side_folded = true;
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(12.0);
                look::glyph(ui, icon::SETTINGS, 14.0, look.dim);
                let r = ui
                    .add(
                        egui::Button::new(RichText::new(tr("chat-settings")).color(look.dim))
                            .frame(false)
                            .selected(state.settings_open),
                    )
                    .on_hover_text(tr("chat-settings-tip"));
                if r.clicked() {
                    state.settings_open = !state.settings_open;
                }
            });
        });
    });
}

fn chats(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    look: &Look,
    tr: &dyn Fn(&str) -> String,
    over: bool,
    out: &mut Vec<Action>,
) {
    let is_open = open(ui, "chats");
    let (band, plus) = look::band(
        ui,
        look,
        look.chats,
        icon::MESSAGES_SQUARE,
        &tr("chat-chats"),
        is_open,
    );
    if band.clicked() {
        toggle(ui, "chats");
    }
    let new = ui
        .put(plus, |ui: &mut Ui| {
            look::icon_button(ui, look, icon::PLUS, &tr("chat-new"))
        })
        .on_hover_text(tr("chat-new-tip"));
    if new.clicked() {
        out.push(Action::NewChat);
        state.side_open = false;
    }
    if !is_open {
        return;
    }
    for c in conv.chats.iter().rev() {
        let current = c.id == conv.current;
        let title = if c.title.is_empty() {
            tr("chat-untitled")
        } else {
            c.title.clone()
        };
        let clicked = look::row(ui, look, current, |ui| {
            look::glyph(ui, icon::MESSAGE_SQUARE, 14.0, look.dim);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let r = name_button(ui, RichText::new(&title));
                    let t = title.clone();
                    r.widget_info(|| WidgetInfo::selected(Role::Button, true, current, t.clone()));
                    r.clicked()
                })
                .inner
            })
            .inner
        });
        if clicked {
            if !current {
                out.push(Action::Select(c.id));
            }
            if over {
                state.side_open = false;
            }
        }
    }
}

fn files(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    let is_open = open(ui, "files");
    let (band, plus) = look::band(
        ui,
        look,
        look.files,
        icon::FOLDER_TREE,
        &tr("chat-files-band"),
        is_open,
    );
    if band.clicked() {
        toggle(ui, "files");
    }
    let add = ui.put(plus, |ui: &mut Ui| {
        look::icon_button(ui, look, icon::PLUS, &tr("chat-files-add"))
    });
    egui::Popup::menu(&add).show(|ui| {
        if ui
            .button(tr("chat-read-folder"))
            .on_hover_text(tr("chat-read-folder-tip"))
            .clicked()
        {
            out.push(Action::AddRead {
                file: false,
                attach: false,
            });
        }
        if ui
            .button(tr("chat-read-file"))
            .on_hover_text(tr("chat-read-file-tip"))
            .clicked()
        {
            out.push(Action::AddRead {
                file: true,
                attach: false,
            });
        }
    });
    if !is_open {
        return;
    }
    // the project folder: read, and written in its write folders
    look::row(ui, look, false, |ui| {
        look::glyph(ui, icon::FOLDER_OPEN, 14.0, look.files.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new(tr("chat-project-tag"))
                    .small()
                    .color(look.faint),
            );
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (text, tip) = match view.project {
                    Some(p) => (
                        RichText::new(short(p)),
                        format!("{}\n{}", p.display(), tr("chat-project-tip")),
                    ),
                    None => (
                        RichText::new(tr("chat-project-none"))
                            .italics()
                            .color(look.dim),
                        tr("chat-project-none-tip"),
                    ),
                };
                let r = name_button(ui, text).on_hover_text(tip);
                let n = match view.project {
                    Some(p) => format!("{}: {}", tr("chat-project"), short(p)),
                    None => tr("chat-project"),
                };
                r.widget_info(|| WidgetInfo::labeled(Role::Button, view.choose_project, n.clone()));
                if r.clicked() && view.choose_project {
                    out.push(Action::ChooseProject);
                }
            });
        });
    });
    for e in &conv.rules.read {
        let path = e.path.display().to_string();
        let info = state
            .info
            .entry(e.path.clone())
            .or_insert_with(|| describe(&e.path, e.file, tr))
            .clone();
        look::row(ui, look, false, |ui| {
            look::glyph(
                ui,
                if e.file { icon::FILE } else { icon::FOLDER },
                14.0,
                look.dim,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                let name = format!("{} {path}", tr("chat-read-remove"));
                let x = look::icon_button(ui, look, icon::X, &name);
                if x.clicked() {
                    out.push(Action::RemoveRead(path.clone()));
                }
                ui.label(RichText::new(info).small().color(look.faint));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let r = name_button(ui, RichText::new(short(&e.path)))
                        .on_hover_text(format!("{path}\n{}", tr("chat-row-attach")));
                    let n = format!("{} {path}", tr("chat-attach-this"));
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, n.clone()));
                    // a click names it in the message being written
                    if r.clicked() {
                        state.attach(e.path.clone());
                    }
                });
            });
        });
    }
    // the list forgets what a row said once its path is gone
    state
        .info
        .retain(|p, _| conv.rules.read.iter().any(|e| e.path == *p));
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 14,
            right: 10,
            top: 4,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.label(
                RichText::new(tr("chat-drop-hint"))
                    .small()
                    .color(look.faint),
            );
        });
}

fn programs(ui: &mut Ui, view: &View<'_>, tr: &dyn Fn(&str) -> String) {
    let look = &view.look;
    if view.programs.is_empty() {
        return;
    }
    let is_open = open(ui, "programs");
    let (band, _) = look::band(
        ui,
        look,
        look.programs,
        icon::BLOCKS,
        &tr("chat-programs"),
        is_open,
    );
    if band.clicked() {
        toggle(ui, "programs");
    }
    if !is_open {
        return;
    }
    for p in view.programs {
        look::row(ui, look, false, |ui| {
            match view.logos.get(&p.prefix) {
                Some(t) => {
                    ui.add(egui::Image::new(t).fit_to_exact_size(vec2(16.0, 16.0)));
                }
                None => look::glyph(ui, icon::BLOCKS, 14.0, look.dim),
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                let c = match p.tone {
                    Tone::Ok => look.ok,
                    Tone::Busy => look.warn,
                    Tone::Off => look.faint,
                };
                look::dot(ui, c, p.tone == Tone::Off);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(&p.name);
                    ui.add(
                        egui::Label::new(RichText::new(&p.state).small().color(look.faint))
                            .truncate(),
                    )
                    .on_hover_text(tr("chat-programs-tip"));
                });
            });
        });
    }
    ui.add_space(6.0);
}

/// Settings: the API key of the assistant chosen, pictures, the theme.
fn settings(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    let (band, _) = look::band(
        ui,
        look,
        (look.dim, look.raised),
        icon::SETTINGS,
        &tr("chat-settings"),
        true,
    );
    if band.clicked() {
        state.settings_open = false;
    }
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let mut pictures = conv.pictures;
            if ui
                .checkbox(&mut pictures, tr("chat-pictures"))
                .on_hover_text(tr("chat-pictures-tip"))
                .changed()
            {
                out.push(Action::Pictures(pictures));
            }
            let can = crate::web::can_search(&conv.provider);
            let mut web = conv.web && can;
            if ui
                .add_enabled(can, egui::Checkbox::new(&mut web, tr("chat-web")))
                .on_hover_text(tr("chat-web-tip"))
                .on_disabled_hover_text(tr("chat-web-none"))
                .changed()
            {
                out.push(Action::Web(web));
            }
            ui.horizontal(|ui| {
                ui.label(tr("chat-python"))
                    .on_hover_text(tr("chat-python-tip"));
                let name = tr("chat-python-choose");
                let r = ui.button(&name).on_hover_text(tr("chat-python-tip"));
                let said = format!("{}: {name}", tr("chat-python"));
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.clone()));
                if r.clicked() {
                    out.push(Action::Python(true));
                }
                if conv.python.is_empty() {
                    ui.label(RichText::new(tr("chat-python-auto")).color(look.faint));
                } else {
                    let auto = format!("{}: {}", tr("chat-python"), tr("chat-python-auto"));
                    if look::icon_button(ui, look, icon::X, &auto).clicked() {
                        out.push(Action::Python(false));
                    }
                    ui.add(
                        egui::Label::new(RichText::new(&conv.python).small().color(look.dim))
                            .truncate(),
                    )
                    .on_hover_text(&conv.python);
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("chat-text-size"))
                    .on_hover_text(tr("chat-text-size-tip"));
                for t in crate::model::TextSize::ALL {
                    let words = tr(&format!("chat-text-{}", t.id()));
                    let name = format!("{}: {words}", tr("chat-text-size"));
                    let r = ui.selectable_label(conv.text_size == t, words);
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::RadioButton,
                            true,
                            conv.text_size == t,
                            name.clone(),
                        )
                    });
                    if r.clicked() && conv.text_size != t {
                        out.push(Action::TextSize(t));
                    }
                }
            });
            key_rows(ui, conv, state, look, tr, out);
            if view.theme_switch {
                let dark = ui.visuals().dark_mode;
                let words = tr(if dark {
                    "chat-theme-light"
                } else {
                    "chat-theme-dark"
                });
                if ui.button(words).clicked() {
                    out.push(Action::ToggleTheme);
                }
            }
        });
}

/// The API key of the provider chosen, for a service that takes one.
/// Also shown above the message box while the key is missing.
pub(super) fn key_rows(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    look: &Look,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let Some((shown, source)) = state
        .providers
        .iter()
        .find(|p| p.id == conv.provider)
        .and_then(|p| p.key.clone())
    else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("chat-key"));
        if shown.is_empty() {
            let edit = TextEdit::singleline(&mut state.key_input)
                .password(true)
                .hint_text(tr("chat-key-hint"))
                .desired_width(150.0);
            let r = ui.add(edit);
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, tr("chat-key")));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let keep = ui
                .add_enabled(
                    !state.key_input.trim().is_empty(),
                    egui::Button::new(tr("chat-key-keep")),
                )
                .on_hover_text(tr("chat-key-keep-tip"))
                .clicked();
            if (keep || enter) && !state.key_input.trim().is_empty() {
                out.push(Action::SetKey(std::mem::take(&mut state.key_input)));
            }
        } else {
            let from = if source == "env" {
                tr("chat-key-env")
            } else {
                tr("chat-key-keychain")
            };
            ui.label(RichText::new(format!("{shown} {from}")).monospace());
            if source != "env"
                && ui
                    .button(tr("chat-key-forget"))
                    .on_hover_text(tr("chat-key-forget-tip"))
                    .clicked()
            {
                out.push(Action::ForgetKey);
            }
        }
    });
    if shown.is_empty() {
        ui.label(RichText::new(tr("chat-key-none")).small().color(look.warn));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(size_words(512), "512 B");
        assert_eq!(size_words(8_500_000), "8.5 MB");
        assert_eq!(size_words(412_000_000), "412 MB");
        assert_eq!(size_words(3_200_000_000), "3.2 GB");
    }
}
