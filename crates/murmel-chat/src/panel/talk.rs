//! The conversation: its head (name, cost, new chat) and the entries,
//! your lines tinted on the right, the answers as text, and the steps of
//! an answer folded into one box (the maintainer's card of 2026-12-09).

use egui::{Align, Frame, Layout, Margin, RichText, Role, ScrollArea, Sense, Ui, WidgetInfo, vec2};
use serde_json::Value;

use super::look::{self, Look, icon};
use super::markdown::code_block;
use super::{Action, PanelState, View, logos, markdown};
use crate::conversation::Conversation;
use crate::model::{Answer, CallState, Entry, JOB_MARK, split_files};

/// The height of the head.
pub(super) const HEAD: f32 = 40.0;

pub(super) fn head(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    side_hidden: bool,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_height(HEAD);
        ui.add_space(10.0);
        let new = look::icon_button(ui, look, icon::SQUARE_PEN, &tr("chat-new"))
            .on_hover_text(tr("chat-new-tip"));
        if new.clicked() {
            out.push(Action::NewChat);
        }
        if let Some(own) = view.own {
            let (glyph, words) = if own {
                (icon::PANEL_RIGHT, "chat-dock")
            } else {
                (icon::EXTERNAL_LINK, "chat-own")
            };
            if look::icon_button(ui, look, glyph, &tr(words)).clicked() {
                out.push(Action::OwnWindow(!own));
            }
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add_space(8.0);
            if side_hidden {
                let r = look::icon_button(ui, look, icon::PANEL_LEFT_OPEN, &tr("chat-side-show"));
                if r.clicked() {
                    state.side_folded = false;
                    state.side_open = true;
                }
            } else {
                ui.add_space(6.0);
            }
            let chat = conv.chat();
            let title = chat
                .map(|c| c.title.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| tr("chat-untitled"));
            if let Some(c) = chat.filter(|c| c.tokens_in + c.tokens_out > 0) {
                let cost = if c.cost_usd > 0.0 {
                    let cap = if conv.cost_cap_usd > 0.0 {
                        format!(" / ${:.2}", conv.cost_cap_usd)
                    } else {
                        String::new()
                    };
                    format!(" · ${:.3}{cap}", c.cost_usd)
                } else {
                    String::new()
                };
                let words = format!(
                    "{} {}{cost}",
                    thousands(c.tokens_in + c.tokens_out),
                    tr("chat-tokens")
                );
                let tip = format!(
                    "{} {} {}, {} {}",
                    tr("chat-tokens"),
                    c.tokens_in,
                    tr("chat-tokens-in"),
                    c.tokens_out,
                    tr("chat-tokens-out")
                );
                // the cost keeps its room; a long name is cut instead
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(words).small().color(look.faint))
                        .on_hover_text(tip);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        title_label(ui, &title);
                    });
                });
            } else {
                title_label(ui, &title);
            }
        });
    });
}

fn title_label(ui: &mut Ui, title: &str) {
    ui.add(egui::Label::new(RichText::new(title).font(look::semibold(14.0))).truncate());
}

/// 12400 as "12 400".
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(c);
    }
    out
}

/// A run of entries drawn as one thing.
enum Block<'a> {
    You(&'a str),
    Says(&'a str),
    Steps(Vec<&'a Entry>),
    Note(&'a str, bool),
}

fn blocks(entries: &[Entry]) -> Vec<Block<'_>> {
    let mut out: Vec<Block<'_>> = Vec::new();
    for e in entries {
        match e {
            // the chat's own word to the assistant, not yours
            Entry::User { text } if text.starts_with(JOB_MARK) => {
                let t = &text[JOB_MARK.len()..];
                out.push(Block::Note(t.split_once(". ").map_or(t, |(l, _)| l), false));
            }
            Entry::User { text } => out.push(Block::You(text)),
            Entry::Assistant { text } => out.push(Block::Says(text)),
            Entry::Note { text, problem } => out.push(Block::Note(text, *problem)),
            Entry::Call { .. } | Entry::Ask { .. } => match out.last_mut() {
                Some(Block::Steps(v)) => v.push(e),
                _ => out.push(Block::Steps(vec![e])),
            },
        }
    }
    out
}

pub(super) fn show(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    waiting: Option<&str>,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    // the scroll bar moves the entries; the room they scroll in stays
    ScrollArea::vertical()
        .id_salt("murmel-chat-entries")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            Frame::NONE
                .inner_margin(Margin {
                    left: 16,
                    right: 18,
                    top: 12,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    look::scale_text(ui, conv.text_size.factor());
                    let Some(chat) = conv.chat().filter(|c| !c.entries.is_empty()) else {
                        empty(ui, state, view, tr, conv.provider == "commands", out);
                        return;
                    };
                    let all = blocks(&chat.entries);
                    let last_steps = all.iter().rposition(|b| matches!(b, Block::Steps(_)));
                    for (i, b) in all.iter().enumerate() {
                        match b {
                            Block::You(text) => you(ui, look, text),
                            Block::Says(text) => {
                                ui.add_space(8.0);
                                markdown(ui, look, text);
                            }
                            Block::Steps(v) => {
                                ui.add_space(8.0);
                                let live = conv.busy() && last_steps == Some(i);
                                steps(ui, state, view, tr, v, live, waiting);
                            }
                            Block::Note(text, problem) => {
                                ui.add_space(6.0);
                                let c = if *problem { look.bad } else { look.faint };
                                ui.label(RichText::new(*text).italics().color(c));
                            }
                        }
                    }
                    ui.add_space(4.0);
                });
        });
}

/// What an empty chat shows: the programs it drives and lines to try.
fn empty(
    ui: &mut Ui,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    typed: bool,
    out: &mut Vec<Action>,
) {
    let look = &view.look;
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        for (id, _, _) in logos::PROGRAMS {
            if let Some(t) = view.logos.get(id) {
                ui.add(egui::Image::new(t).fit_to_exact_size(vec2(28.0, 28.0)));
            }
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new(tr("chat-empty-title")).font(look::semibold(16.0)));
    ui.add_space(2.0);
    ui.label(RichText::new(tr("chat-empty")).color(look.dim));
    ui.add_space(8.0);
    if view.project.is_none() && view.choose_project {
        let r = ui.add(
            egui::Button::new(RichText::new(tr("chat-project-choose")).color(look.accent))
                .fill(look.raised)
                .corner_radius(8.0),
        );
        if r.clicked() {
            out.push(Action::ChooseProject);
        }
        ui.label(
            RichText::new(tr("chat-project-why"))
                .small()
                .color(look.faint),
        );
        ui.add_space(8.0);
    }
    // typed commands for the offline assistant, plain words for the others
    let keys: &[&str] = if typed {
        &["chat-example-1", "chat-example-2"]
    } else {
        &[
            "chat-ask-example-1",
            "chat-ask-example-2",
            "chat-ask-example-3",
        ]
    };
    for k in keys {
        let line = tr(k);
        let r = ui.add(
            egui::Button::new(RichText::new(&line).color(look.text))
                .fill(look.raised)
                .corner_radius(8.0),
        );
        if r.clicked() {
            state.input = line;
            state.focus_input = true;
        }
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new(tr("chat-drop-hint"))
            .small()
            .color(look.faint),
    );
}

/// A path as a chip: an icon and the last part of the path, the whole
/// path as its tip.
pub(super) fn chip(
    ui: &mut Ui,
    look: &Look,
    path: &str,
    fill: egui::Color32,
    cross: bool,
) -> egui::Response {
    let p = std::path::Path::new(path);
    let folder = p.is_dir();
    let name = p
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().to_string());
    Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, look.line))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            look::glyph(
                ui,
                if folder { icon::FOLDER } else { icon::FILE },
                12.0,
                look.dim,
            );
            ui.add(egui::Label::new(RichText::new(name).small()).selectable(false));
            if cross {
                look::glyph(ui, icon::X, 11.0, look.faint);
            }
        })
        .response
        .on_hover_text(path)
}

/// Your line: tinted, on the right, with what you attached as chips.
fn you(ui: &mut Ui, look: &Look, text: &str) {
    let (typed, files) = split_files(text);
    ui.add_space(10.0);
    ui.with_layout(Layout::top_down(Align::Max), |ui| {
        let max = (ui.available_width() * 0.84).max(120.0);
        Frame::new()
            .fill(look.tint())
            .corner_radius(egui::CornerRadius {
                nw: 10,
                ne: 10,
                sw: 10,
                se: 2,
            })
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_max_width(max);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    if !typed.is_empty() {
                        ui.label(typed);
                    }
                    if !files.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for f in &files {
                                chip(ui, look, f, look.panel, false);
                            }
                        });
                    }
                });
            });
    });
}

/// The colour of a call's state, and whether its dot is hollow.
fn mark(look: &Look, s: CallState) -> (egui::Color32, bool) {
    match s {
        CallState::Waiting | CallState::Running => (look.warn, false),
        CallState::Finished => (look.ok, false),
        CallState::Failed => (look.bad, false),
        CallState::Refused => (look.faint, true),
    }
}

/// A tool's name in plain words: its translated label when the window
/// has one, else its name without the program, as words.
pub(super) fn step_name(tool: &str, home: &str, tr: &dyn Fn(&str) -> String) -> String {
    let program = logos::program_of(tool, home);
    let bare = tool
        .strip_prefix(program)
        .and_then(|r| r.strip_prefix('.'))
        .unwrap_or(tool);
    let key = format!("tool-{}", bare.replace(['.', '_'], "-"));
    let words = tr(&key);
    if words != key {
        return words;
    }
    let mut s = bare.replace(['.', '_'], " ");
    if let Some(f) = s.get(..1) {
        let up = f.to_uppercase();
        s.replace_range(..1, &up);
    }
    s
}

/// 38 s, 1 min 12 s.
pub(super) fn seconds_words(s: f64) -> String {
    if s < 60.0 {
        if s < 10.0 {
            format!("{s:.1} s")
        } else {
            format!("{s:.0} s")
        }
    } else {
        let whole = s.round() as u64;
        format!("{} min {} s", whole / 60, whole % 60)
    }
}

/// `35% meshing` as (0.35, "meshing").
pub(super) fn percent(summary: &str) -> Option<(f32, &str)> {
    let (n, rest) = summary.split_once('%')?;
    let v: f32 = n.trim().parse().ok()?;
    (0.0..=100.0)
        .contains(&v)
        .then_some((v / 100.0, rest.trim()))
}

/// The steps of one answer in a box: a head that folds it (how many,
/// whether it runs or waits, how long) and a row per call.
fn steps(
    ui: &mut Ui,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    entries: &[&Entry],
    live: bool,
    waiting: Option<&str>,
) {
    let look = &view.look;
    let calls: Vec<&Entry> = entries
        .iter()
        .copied()
        .filter(|e| matches!(e, Entry::Call { .. }))
        .collect();
    let Some(Entry::Call { id: first, .. }) = calls.first() else {
        return;
    };
    let total: f64 = calls
        .iter()
        .map(|e| match e {
            Entry::Call { seconds, .. } => *seconds,
            _ => 0.0,
        })
        .sum();
    let asks = calls.iter().any(
        |e| matches!(e, Entry::Call { id, state: CallState::Waiting, .. } if Some(id.as_str()) == waiting),
    );
    let running = calls.iter().any(|e| {
        matches!(
            e,
            Entry::Call {
                state: CallState::Running,
                ..
            }
        )
    });
    let failed = calls.iter().any(|e| {
        matches!(
            e,
            Entry::Call {
                state: CallState::Failed,
                ..
            }
        )
    });
    let is_open = state.steps.get(first).copied().unwrap_or(live || asks);
    let n = calls.len();
    let mut words = format!(
        "{n} {}",
        tr(if n == 1 { "chat-step" } else { "chat-steps" })
    );
    if asks {
        words.push_str(&format!(" · {}", tr("chat-steps-waiting")));
    } else if running {
        words.push_str(&format!(" · {}", tr("chat-steps-running")));
    }
    if total >= 0.05 {
        words.push_str(&format!(" · {}", seconds_words(total)));
    }
    let stroke = egui::Stroke::new(1.0, look.line);
    Frame::new()
        .stroke(stroke)
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            // the head
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
            let r = if is_open {
                egui::CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                }
            } else {
                egui::CornerRadius::same(8)
            };
            ui.painter().rect_filled(rect, r, look.raised);
            let y = rect.center().y;
            look::paint_glyph(
                ui,
                egui::pos2(rect.left() + 14.0, y),
                if is_open {
                    icon::CHEVRON_DOWN
                } else {
                    icon::CHEVRON_RIGHT
                },
                13.0,
                look.dim,
            );
            let g = ui.painter().layout_no_wrap(
                words.clone(),
                egui::FontId::proportional(12.5),
                look.dim,
            );
            let end = rect.left() + 28.0 + g.size().x;
            ui.painter().galley(
                egui::pos2(rect.left() + 28.0, y - g.size().y / 2.0),
                g,
                look.dim,
            );
            if !is_open && !running && !asks {
                // folded: one dot says how it went
                let c = if failed { look.bad } else { look.ok };
                ui.painter()
                    .circle_filled(egui::pos2(end + 12.0, y), 4.0, c);
            }
            let name = words.clone();
            resp.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, name.clone()));
            if resp.clicked() {
                state.steps.insert(first.clone(), !is_open);
            }
            if !is_open {
                return;
            }
            for e in &calls {
                let Entry::Call {
                    id,
                    tool,
                    input,
                    state: s,
                    summary,
                    result,
                    seconds,
                    step,
                    ..
                } = e
                else {
                    continue;
                };
                // what you answered to its question, if it asked
                let answered = entries.iter().find_map(|a| match a {
                    Entry::Ask {
                        id: aid, answer, ..
                    } if aid == id => Some(*answer),
                    _ => None,
                });
                let line = ui.cursor().top();
                ui.painter().hline(rect.x_range(), line, stroke);
                call_row(
                    ui,
                    state,
                    view,
                    tr,
                    CallRow {
                        id,
                        tool,
                        input,
                        state: *s,
                        summary,
                        result,
                        seconds: *seconds,
                        step: *step,
                        answered,
                        asks_now: Some(id.as_str()) == waiting,
                    },
                );
            }
        });
}

struct CallRow<'a> {
    id: &'a str,
    tool: &'a str,
    input: &'a Value,
    state: CallState,
    summary: &'a str,
    result: &'a Value,
    seconds: f64,
    step: Option<usize>,
    /// Your answer to its question (`Some(None)`: asked, not answered).
    answered: Option<Option<Answer>>,
    asks_now: bool,
}

/// A call as one row: its state, its program, what it does in plain
/// words and what came of it; a click opens its input and result.
fn call_row(
    ui: &mut Ui,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
    c: CallRow<'_>,
) {
    let look = &view.look;
    let open = state.open.contains(c.id);
    let name = step_name(c.tool, view.home, tr);
    let w = ui.available_width();
    let row = ui.allocate_ui_with_layout(
        vec2(w, look.row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(w, look.row));
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.add_space(10.0);
            let (color, hollow) = mark(look, c.state);
            look::dot(ui, color, hollow);
            let program = logos::program_of(c.tool, view.home);
            if crate::web::is_web(c.tool) {
                // the assistant's own search, none of the programs'
                look::glyph(ui, icon::GLOBE, 14.0, look.dim);
            } else if crate::files::is_own(c.tool) || crate::python::is_own(c.tool) {
                look::glyph(ui, icon::FILE, 14.0, look.dim);
            } else if let Some(t) = view.logos.get(program) {
                ui.add(egui::Image::new(t).fit_to_exact_size(vec2(14.0, 14.0)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                if c.seconds >= 0.05 && c.state != CallState::Running {
                    ui.label(
                        RichText::new(seconds_words(c.seconds))
                            .small()
                            .color(look.faint),
                    );
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let r = ui
                        .add(
                            egui::Button::new(RichText::new(&name).size(12.5))
                                .frame(false)
                                .selected(open),
                        )
                        .on_hover_text(c.tool);
                    let said = if c.asks_now {
                        tr("chat-asks-first")
                    } else {
                        match c.answered {
                            Some(Some(Answer::Always)) if c.summary.is_empty() => {
                                tr("chat-allowed-always")
                            }
                            Some(Some(Answer::Refuse)) | Some(None)
                                if c.state == CallState::Refused && c.summary.is_empty() =>
                            {
                                tr("chat-refused")
                            }
                            _ => c.summary.to_string(),
                        }
                    };
                    let mut words = said.as_str();
                    if c.state == CallState::Running
                        && let Some((part, rest)) = percent(&said)
                    {
                        let (bar, _) = ui.allocate_exact_size(vec2(90.0, 4.0), Sense::hover());
                        ui.painter().rect_filled(bar, 2.0, look.line);
                        let mut done = bar;
                        done.set_width(bar.width() * part);
                        ui.painter().rect_filled(done, 2.0, look.accent);
                        ui.label(
                            RichText::new(format!("{:.0} %", part * 100.0))
                                .small()
                                .monospace()
                                .color(look.dim),
                        );
                        words = rest;
                    }
                    if !words.is_empty() {
                        let c2 = if c.state == CallState::Failed {
                            look.bad
                        } else {
                            look.dim
                        };
                        ui.add(
                            egui::Label::new(RichText::new(words).small().monospace().color(c2))
                                .truncate(),
                        );
                    }
                    r
                })
                .inner
            })
            .inner
        },
    );
    if row.inner.clicked() {
        if open {
            state.open.remove(c.id);
        } else {
            state.open.insert(c.id.to_string());
        }
    }
    if open {
        Frame::new()
            .fill(look.side)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                if crate::web::is_web(c.tool) {
                    web_detail(ui, look, tr, &c);
                    return;
                }
                if crate::python::is_own(c.tool) {
                    script_detail(ui, look, tr, &c);
                    return;
                }
                if crate::files::is_own(c.tool) && c.state != CallState::Failed {
                    file_detail(ui, look, tr, &c);
                    return;
                }
                ui.label(RichText::new(c.tool).small().monospace().color(look.dim));
                ui.label(RichText::new(tr("chat-input-label")).small().strong());
                ui.label(RichText::new(pretty(c.input)).small().monospace());
                if !c.result.is_null() {
                    ui.label(RichText::new(tr("chat-result-label")).small().strong());
                    ui.label(RichText::new(pretty(c.result)).small().monospace());
                }
                if let Some(n) = c.step {
                    ui.label(
                        RichText::new(format!("{} {n}", tr("chat-undo-step")))
                            .small()
                            .color(look.faint),
                    );
                }
            });
    }
}

/// An opened web step: what was asked, and the pages as links.
fn web_detail(ui: &mut Ui, look: &Look, tr: &dyn Fn(&str) -> String, c: &CallRow<'_>) {
    if let Some(q) = c.input["query"].as_str() {
        ui.label(RichText::new(q).small());
    }
    if let Some(p) = c.result["problem"].as_str() {
        ui.label(RichText::new(p).small());
    }
    let pages = c.result["pages"].as_array().map_or(&[][..], Vec::as_slice);
    let mut links: Vec<(&str, &str)> = pages
        .iter()
        .filter_map(|p| Some((p["url"].as_str()?, p["title"].as_str().unwrap_or_default())))
        .collect();
    if links.is_empty()
        && let Some(u) = c.input["url"].as_str()
    {
        links.push((u, ""));
    }
    links.retain(|(u, _)| crate::web::is_address(u));
    if links.is_empty() {
        return;
    }
    ui.label(RichText::new(tr("chat-web-pages")).small().color(look.dim));
    for (url, title) in links {
        let site = crate::web::site(url);
        let words = if title.is_empty() {
            url.to_string()
        } else {
            format!("{title} ({site})")
        };
        ui.add(
            egui::Hyperlink::from_label_and_url(
                RichText::new(words).small().color(look.accent),
                url,
            )
            .open_in_new_tab(true),
        );
    }
}

/// An opened Python step: what ran, and what it printed (so far).
fn script_detail(ui: &mut Ui, look: &Look, tr: &dyn Fn(&str) -> String, c: &CallRow<'_>) {
    for f in c.input["files"].as_array().into_iter().flatten() {
        let name = f["path"].as_str().unwrap_or_default();
        ui.label(RichText::new(name).small().monospace().color(look.dim));
        code_block(ui, look, &cut(f["text"].as_str().unwrap_or_default()));
    }
    for l in c.input["commands"].as_array().into_iter().flatten() {
        code_block(ui, look, l.as_str().unwrap_or_default());
    }
    match c.result["output"].as_str() {
        Some(o) => {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("chat-output-label")).small().strong());
                if !o.is_empty() && ui.small_button(tr("chat-copy")).clicked() {
                    ui.ctx().copy_text(o.to_string());
                }
            });
            code_block(ui, look, &crate::python::tail(o, 4000));
        }
        None if !c.result.is_null() => {
            ui.label(RichText::new(pretty(c.result)).small().monospace());
        }
        None => {}
    }
}

/// An opened file step: the text as it stands in the file, to copy.
fn file_detail(ui: &mut Ui, look: &Look, tr: &dyn Fn(&str) -> String, c: &CallRow<'_>) {
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let named = text(c.result, "path");
    let name = if named.is_empty() {
        c.input["path"].as_str().unwrap_or_default().to_string()
    } else {
        named
    };
    let parts: Vec<String> = match c.tool {
        crate::files::WRITE => vec![text(c.input, "text")],
        crate::files::EDIT => vec![text(c.input, "old_text"), text(c.input, "new_text")],
        crate::files::READ => vec![text(c.result, "text")],
        _ => {
            ui.label(RichText::new(pretty(c.result)).small().monospace());
            return;
        }
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(&name).small().monospace().color(look.dim));
        if let Some(e) = c.result["earlier"].as_str() {
            ui.label(RichText::new(format!("← {e}")).small().color(look.faint));
        }
        let copy = parts.last().filter(|t| !t.is_empty());
        if let Some(t) = copy
            && ui.small_button(tr("chat-copy")).clicked()
        {
            ui.ctx().copy_text(t.clone());
        }
    });
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            ui.label(
                RichText::new(tr("chat-file-becomes"))
                    .small()
                    .color(look.dim),
            );
        }
        if !p.is_empty() {
            code_block(ui, look, &cut(p));
        }
    }
}

/// JSON for people, cut when long.
fn pretty(v: &Value) -> String {
    cut(&serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()))
}

/// The start of a long text.
fn cut(s: &str) -> String {
    const MAX: usize = 4000;
    match s.char_indices().nth(MAX) {
        Some((i, _)) => format!("{}\n…", &s[..i]),
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a step reads in plain words: the window's own label
    /// for a tool when it has one, else the tool's name without its
    /// program, as words. Breaks when a row shows `kofl.mesh.build`
    /// again, or drops the first word of a tool without a program.
    #[test]
    fn steps_read_in_plain_words() {
        let none = |k: &str| k.to_string();
        assert_eq!(step_name("kofl.mesh.build", "murmel", &none), "Mesh build");
        assert_eq!(step_name("view.fit", "murmel", &none), "View fit");
        assert_eq!(
            step_name("murmel.export.image", "ratsch", &none),
            "Export image"
        );
        let some = |k: &str| {
            if k == "tool-view-fit" {
                "Fit the view".to_string()
            } else {
                k.to_string()
            }
        };
        assert_eq!(step_name("view.fit", "murmel", &some), "Fit the view");
        assert_eq!(
            step_name("murmel.view.fit", "ratsch", &some),
            "Fit the view"
        );
    }

    #[test]
    fn progress_and_times_read_well() {
        assert_eq!(percent("35% meshing"), Some((0.35, "meshing")));
        assert_eq!(percent("built"), None);
        assert_eq!(percent("120% odd"), None);
        assert_eq!(seconds_words(3.21), "3.2 s");
        assert_eq!(seconds_words(38.4), "38 s");
        assert_eq!(seconds_words(72.0), "1 min 12 s");
        assert_eq!(thousands(12400), "12\u{2009}400");
        assert_eq!(thousands(999), "999");
    }

    /// Invariant: the calls and questions between two texts are one
    /// steps box, in order. Breaks when each call gets a box of its own
    /// or a note is swallowed by the box before it.
    #[test]
    fn calls_between_texts_are_one_block() {
        let call = |id: &str| Entry::Call {
            id: id.into(),
            tool: "view.fit".into(),
            input: Value::Null,
            state: CallState::Finished,
            kind: crate::policy::Kind::Look,
            summary: String::new(),
            result: Value::Null,
            seconds: 0.0,
            step: None,
        };
        let e = vec![
            Entry::User { text: "go".into() },
            call("a"),
            call("b"),
            Entry::Assistant { text: "ok".into() },
            call("c"),
            Entry::Note {
                text: "stopped".into(),
                problem: false,
            },
        ];
        let b = blocks(&e);
        assert_eq!(b.len(), 5);
        assert!(matches!(&b[1], Block::Steps(v) if v.len() == 2));
        assert!(matches!(&b[3], Block::Steps(v) if v.len() == 1));
        assert!(matches!(b[4], Block::Note("stopped", false)));
    }
}
