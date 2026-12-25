//! The foot of the conversation: a question waiting for your answer,
//! pinned where it cannot scroll away; problems; and the message box,
//! whose frame stays put while its text scrolls inside (the maintainer,
//! 2026-12-09: "the slider should work on the text inside").

use egui::{
    Align, Frame, Key, Layout, Margin, RichText, Role, ScrollArea, Sense, Stroke, TextEdit, Ui,
    WidgetInfo, vec2,
};

use super::look::{self, Look, icon};
use super::{Action, INPUT_MAX_ROWS, INPUT_ROWS, PanelState, View, input_id, logos, side, talk};
use crate::conversation::Conversation;
use crate::model::{Answer, Entry, with_files};
use crate::policy::Kind;

/// How far the assistant's first job is, where its program says so.
fn working(conv: &Conversation) -> Option<f32> {
    let job = conv.jobs().into_iter().next()?;
    Some(talk::percent(job["progress"].as_str()?)?.0)
}

pub(super) fn foot(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    waiting: Option<&str>,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    Frame::NONE
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 6,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            jobs(ui, conv, view, tr, out);
            if let Some(id) = waiting {
                ask_card(ui, conv, view, tr, id, out);
            }
            for n in view.notices {
                ui.label(RichText::new(n).small().color(look.warn));
            }
            let key_missing = state
                .providers
                .iter()
                .find(|p| p.id == conv.provider)
                .and_then(|p| p.key.as_ref())
                .is_some_and(|(shown, _)| shown.is_empty());
            if key_missing {
                side::key_rows(ui, conv, state, look, tr, out);
            }
            message_box(ui, conv, state, view, tr, out);
        });
}

/// The jobs in the background, one row each: what runs, how far it is,
/// for how long, and a button that ends it.
fn jobs(
    ui: &mut Ui,
    conv: &Conversation,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    for j in conv.jobs() {
        let (id, tool) = (
            j["job"].as_str().unwrap_or_default(),
            j["tool"].as_str().unwrap_or_default(),
        );
        let name = talk::step_name(tool, view.home, tr);
        Frame::new()
            .fill(look.raised)
            .corner_radius(8.0)
            .inner_margin(Margin::symmetric(10, 4))
            .show(ui, |ui| {
                // as tall as its row, not as the room left
                let size = vec2(ui.available_width(), look.row);
                ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                    let end = format!("{}: {name}", tr("chat-job-stop"));
                    if look::icon_button(ui, look, icon::X, &end).clicked() {
                        out.push(Action::StopJob(id.into()));
                    }
                    let s = j["seconds"].as_f64().unwrap_or_default();
                    ui.label(
                        RichText::new(if s < 60.0 {
                            format!("{s:.0} s")
                        } else {
                            talk::seconds_words(s)
                        })
                        .small()
                        .color(look.faint),
                    );
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        look::dot(ui, look.warn, false);
                        if let Some(t) = view.logos.get(logos::program_of(tool, view.home))
                            && !crate::python::is_own(tool)
                        {
                            ui.add(egui::Image::new(t).fit_to_exact_size(vec2(14.0, 14.0)));
                        }
                        ui.label(RichText::new(&name).size(12.5))
                            .on_hover_text(format!("{}\n{id}: {tool}", tr("chat-job-tip")));
                        let said = j["progress"].as_str().unwrap_or_default();
                        let words = match talk::percent(said) {
                            Some((part, rest)) => format!("{:.0} % {rest}", part * 100.0),
                            None => said.to_string(),
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(words).small().monospace().color(look.dim),
                            )
                            .truncate(),
                        );
                    });
                });
            });
    }
}

/// The question about call `id`: what would run, in which program, of
/// which kind and why it asks, with the three answers.
fn ask_card(
    ui: &mut Ui,
    conv: &Conversation,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    id: &str,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    let Some((tool, kind, why)) = conv.chat().and_then(|c| {
        c.entries.iter().rev().find_map(|e| match e {
            Entry::Ask {
                id: aid,
                tool,
                kind,
                why,
                ..
            } if aid == id => Some((tool.as_str(), *kind, why.as_str())),
            _ => None,
        })
    }) else {
        return;
    };
    let input = conv
        .chat()
        .and_then(|c| c.call(id))
        .map_or(&serde_json::Value::Null, |(_, i)| i);
    let own = crate::python::is_own(tool);
    let program = if own {
        "python"
    } else {
        logos::program_of(tool, view.home)
    };
    Frame::new()
        .fill(look.files.1)
        .stroke(Stroke::new(1.5, look.warn))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                look::glyph(ui, icon::SHIELD_QUESTION, 16.0, look.warn);
                if let Some(t) = view.logos.get(program) {
                    ui.add(egui::Image::new(t).fit_to_exact_size(vec2(16.0, 16.0)));
                }
                ui.label(
                    RichText::new(format!(
                        "{}: {}?",
                        tr("chat-ask"),
                        talk::step_name(tool, view.home, tr)
                    ))
                    .font(look::semibold(13.5)),
                );
            });
            let program_name = logos::PROGRAMS
                .iter()
                .find(|(p, _, _)| *p == program)
                .map(|(_, n, _)| format!("{n} · "))
                .unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(
                    RichText::new(format!(
                        "{program_name}{} · ",
                        tr(&format!("kind-{}", kind.id()))
                    ))
                    .small()
                    .color(look.dim),
                );
                ui.label(RichText::new(tool).small().monospace().color(look.dim));
            });
            if !why.is_empty() {
                ui.label(RichText::new(why).small());
            }
            if own {
                script_text(ui, look, tr, tool, input);
            }
            ui.horizontal_wrapped(|ui| {
                let mut answer = |a: Answer| {
                    out.push(Action::Answer {
                        id: id.into(),
                        answer: a,
                    });
                };
                let once = ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr(if own { "chat-python-once" } else { "chat-once" }))
                                .font(look::semibold(13.0))
                                .color(look.side),
                        )
                        .fill(look.accent)
                        .corner_radius(7.0),
                    )
                    .on_hover_text(tr("chat-once-tip"));
                if once.clicked() {
                    answer(Answer::Once);
                }
                // a path outside your folders: "always" adds its folder
                let always = if kind == Kind::Outside {
                    ("chat-read-always", "chat-read-always-tip")
                } else if own {
                    ("chat-python-always", "chat-python-always-tip")
                } else {
                    ("chat-always", "chat-always-tip")
                };
                // an install and a script without a fence ask each time
                let offered = !own || crate::python::may_allow(tool, input);
                if offered
                    && ui
                        .button(tr(always.0))
                        .on_hover_text(tr(always.1))
                        .clicked()
                {
                    answer(Answer::Always);
                }
                if ui
                    .button(tr("chat-refuse"))
                    .on_hover_text(tr("chat-refuse-tip"))
                    .clicked()
                {
                    answer(Answer::Refuse);
                }
            });
            ui.label(RichText::new(tr("chat-ask-keys")).small().color(look.faint));
        });
}

/// What a Python call would run, as it stands in the files (the
/// maintainer's card of 2026-12-23: the card shows the script), and
/// whether the fence holds it.
fn script_text(
    ui: &mut Ui,
    look: &Look,
    tr: &dyn Fn(&str) -> String,
    tool: &str,
    input: &serde_json::Value,
) {
    let words = |k: &str| -> Vec<String> {
        input[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    };
    ScrollArea::vertical()
        .id_salt("murmel-chat-script")
        .max_height(220.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for c in words("commands") {
                super::markdown::code_block(ui, look, &c);
            }
            for f in input["files"].as_array().into_iter().flatten() {
                let name = f["path"].as_str().unwrap_or_default();
                ui.label(RichText::new(name).small().monospace().color(look.dim));
                super::markdown::code_block(ui, look, f["text"].as_str().unwrap_or_default());
            }
        });
    let args = words("args");
    if !args.is_empty() {
        ui.label(
            RichText::new(args.join(" "))
                .small()
                .monospace()
                .color(look.dim),
        );
    }
    if tool == crate::python::RUN {
        let (key, color) = if input["fenced"] == true {
            ("chat-python-fenced", look.dim)
        } else {
            ("chat-python-open", look.bad)
        };
        ui.label(RichText::new(tr(key)).small().color(color));
    }
}

/// The message box: what you attached as chips, the text, and a row
/// with the paperclip, the assistant and Send.
fn message_box(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    let busy = conv.busy();
    let asked = conv.waiting().is_some();
    let focused = ui.memory(|m| m.has_focus(input_id()));
    let dropping = ui.input(|i| !i.raw.hovered_files.is_empty());
    let stroke = if dropping {
        Stroke::new(2.0, look.accent)
    } else if focused {
        Stroke::new(1.5, look.accent)
    } else {
        Stroke::new(1.0, look.line)
    };
    Frame::new()
        .fill(look.side)
        .stroke(stroke)
        .corner_radius(10.0)
        .inner_margin(Margin {
            left: 10,
            right: 8,
            top: 8,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            if dropping {
                ui.label(RichText::new(tr("chat-drop-now")).color(look.accent));
            }
            if !state.attached.is_empty() {
                let mut gone = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                    for (i, p) in state.attached.iter().enumerate() {
                        let path = p.display().to_string();
                        let r = talk::chip(ui, look, &path, look.raised, true);
                        let name = format!("{} {path}", tr("chat-detach"));
                        let r = r.interact(egui::Sense::click()).on_hover_text(&name);
                        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
                        if r.clicked() {
                            gone = Some(i);
                        }
                    }
                });
                if let Some(i) = gone {
                    state.attached.remove(i);
                }
            }
            // the text scrolls inside the box; the frame around it does
            // not move. Enter starts a new line; Cmd/Ctrl+Enter sends
            // (the maintainer's card of 2026-12-09)
            let size = conv.text_size.factor();
            let row = ui.text_style_height(&egui::TextStyle::Body) * size;
            let edit = TextEdit::multiline(&mut state.input)
                .id(input_id())
                .hint_text(tr("chat-hint"))
                .desired_rows(INPUT_ROWS)
                .desired_width(f32::INFINITY)
                .frame(Frame::NONE);
            let r = ScrollArea::vertical()
                .id_salt("murmel-chat-input-scroll")
                .max_height(row * INPUT_MAX_ROWS as f32 + 4.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    look::scale_text(ui, size);
                    ui.add_enabled(!asked, edit)
                })
                .inner;
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, !asked, tr("chat-input")));
            // you can write the next message while the assistant answers
            // (Enter sends it once the answer ended); only a question
            // takes the keyboard, because Enter answers it
            if state.focus_input && !asked {
                r.request_focus();
                state.focus_input = false;
            }
            let enter =
                r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.command);
            // a row of its own height: `with_layout` would take all the
            // height left, so the foot measured once tall (a question
            // pinned above the box) would never shrink again
            let row_h = ui.spacing().interact_size.y.max(26.0) + 2.0;
            let row = vec2(ui.available_width(), row_h);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    let stop = ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr("chat-stop")).font(look::semibold(13.0)),
                            )
                            .corner_radius(7.0)
                            .min_size(vec2(0.0, 26.0)),
                        )
                        .on_hover_text(tr("chat-stop-tip"));
                    if stop.clicked() {
                        out.push(Action::Stop);
                    }
                } else {
                    let can = !state.input.trim().is_empty() || !state.attached.is_empty();
                    let text = RichText::new(tr("chat-send"))
                        .font(look::semibold(13.0))
                        .color(if can { look.side } else { look.faint });
                    let mut b = egui::Button::new(text)
                        .corner_radius(7.0)
                        .min_size(vec2(0.0, 26.0));
                    if can {
                        b = b.fill(look.accent);
                    }
                    let send = ui.add_enabled(can, b).clicked();
                    if can && (send || enter) {
                        let text = with_files(state.input.trim(), &state.attached);
                        out.push(Action::Send(text));
                        state.input.clear();
                        state.attached.clear();
                        state.focus_input = true;
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let clip = look::icon_button(ui, look, icon::PAPERCLIP, &tr("chat-attach"));
                    egui::Popup::menu(&clip).show(|ui| {
                        if ui
                            .button(tr("chat-read-folder"))
                            .on_hover_text(tr("chat-read-folder-tip"))
                            .clicked()
                        {
                            out.push(Action::AddRead {
                                file: false,
                                attach: true,
                            });
                        }
                        if ui
                            .button(tr("chat-read-file"))
                            .on_hover_text(tr("chat-read-file-tip"))
                            .clicked()
                        {
                            out.push(Action::AddRead {
                                file: true,
                                attach: true,
                            });
                        }
                    });
                    web_button(ui, conv, look, tr, out);
                    assistant(ui, conv, state, look, tr, out);
                    if conv.waiting().is_some() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr("chat-waiting")).small().color(look.warn),
                            )
                            .truncate(),
                        );
                    } else if busy {
                        if let Some(paint) = view.busy {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
                            paint(ui, r, working(conv));
                        } else {
                            ui.add(egui::Spinner::new().size(12.0));
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr("chat-working")).small().color(look.dim),
                            )
                            .truncate(),
                        );
                    } else {
                        // with text to send, the key that sends it stands
                        // out: Enter alone sends nothing
                        let mac = cfg!(target_os = "macos");
                        let ready = !state.input.trim().is_empty();
                        let (key, color) = match (ready, mac) {
                            (true, true) => ("chat-keys-send-mac", look.accent),
                            (true, false) => ("chat-keys-send", look.accent),
                            (false, true) => ("chat-keys-mac", look.faint),
                            (false, false) => ("chat-keys", look.faint),
                        };
                        ui.add(
                            egui::Label::new(RichText::new(tr(key)).small().color(color))
                                .truncate(),
                        );
                    }
                });
            });
        });
}

/// The globe beside the assistant: whether it may search the web, and a
/// click changes it. Dimmed for an assistant without a web search.
fn web_button(
    ui: &mut Ui,
    conv: &Conversation,
    look: &Look,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let can = crate::web::can_search(&conv.provider);
    let on = can && conv.web;
    let color = if on { look.accent } else { look.faint };
    let glyph = RichText::new(icon::GLOBE).font(look::icons(15.0));
    let button = egui::Button::new(glyph.color(color))
        .frame(false)
        .min_size(vec2(26.0, 26.0));
    let r = ui
        .add_enabled(can, button)
        .on_hover_text(tr(if on {
            "chat-web-is-on"
        } else {
            "chat-web-is-off"
        }))
        .on_disabled_hover_text(tr("chat-web-none"));
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, can, on, tr("chat-web")));
    if !on {
        // a stroke across it, so that the colour is not all that tells
        let c = r.rect.center();
        ui.painter().line_segment(
            [c + vec2(-7.0, 7.0), c + vec2(7.0, -7.0)],
            Stroke::new(1.5, color),
        );
    }
    if r.clicked() {
        out.push(Action::Web(!conv.web));
    }
}

/// The assistant and its model as one chip; a click opens the choice.
fn assistant(
    ui: &mut Ui,
    conv: &Conversation,
    state: &PanelState,
    look: &Look,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    if state.providers.is_empty() {
        return;
    }
    let label = state
        .providers
        .iter()
        .find(|p| p.id == conv.provider)
        .map_or_else(|| conv.provider.clone(), |p| p.label.clone());
    let chosen = conv.models.get(&conv.provider).cloned().unwrap_or_default();
    let shown = if chosen.is_empty() {
        label.clone()
    } else {
        format!("{label} · {chosen}")
    };
    let chip = ui
        .add(
            egui::Button::new((
                RichText::new(icon::SPARKLES)
                    .font(look::icons(12.0))
                    .color(look.dim),
                RichText::new(&shown).small(),
                RichText::new(icon::CHEVRON_DOWN)
                    .font(look::icons(11.0))
                    .color(look.dim),
            ))
            .fill(look.raised)
            .stroke(Stroke::new(1.0, look.line))
            .corner_radius(12.0)
            .min_size(vec2(0.0, 24.0)),
        )
        .on_hover_text(tr("chat-provider-tip"));
    let name = format!("{}: {shown}", tr("chat-provider"));
    chip.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
    egui::Popup::menu(&chip).show(|ui| {
        ui.label(RichText::new(tr("chat-provider")).small().color(look.dim));
        for p in &state.providers {
            let r = ui.add_enabled(
                p.missing.is_none(),
                egui::Button::selectable(p.id == conv.provider, &p.label),
            );
            let r = match &p.missing {
                Some(m) => r.on_disabled_hover_text(m),
                None => r,
            };
            if r.clicked() && p.id != conv.provider {
                out.push(Action::Provider(p.id.clone()));
            }
        }
        if !state.models.is_empty() {
            ui.separator();
            ui.label(RichText::new(tr("chat-model")).small().color(look.dim));
            if ui
                .add(egui::Button::selectable(
                    chosen.is_empty(),
                    tr("chat-model-default"),
                ))
                .clicked()
                && !chosen.is_empty()
            {
                out.push(Action::Model(String::new()));
            }
            for m in &state.models {
                if ui
                    .add(egui::Button::selectable(*m == chosen, m.as_str()))
                    .clicked()
                    && *m != chosen
                {
                    out.push(Action::Model(m.clone()));
                }
            }
        }
    });
}
