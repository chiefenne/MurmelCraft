//! The chat panel, drawn with egui, for MurmelCraft's window and the
//! standalone chat window alike.
//!
//! The panel only draws: it reads a [`Conversation`] and returns what you
//! did as [`Action`]s. MurmelCraft turns each action into a `chat.*` tool
//! call, so it is journaled and scriptable like every other change; the
//! standalone window applies them directly. Words come through a
//! translator, colours from the egui theme, so each window keeps its look.

use std::collections::HashSet;

use egui::{
    Align, Color32, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, RichText,
    ScrollArea, TextEdit, Ui,
};
use serde_json::Value;

use crate::conversation::Conversation;
use crate::model::{Answer, CallState, Entry};

/// What you did in the panel this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Send the line to the provider chosen.
    Send(String),
    /// Stop the answer under way.
    Stop,
    /// Your answer to the question about call `id`.
    Answer { id: String, answer: Answer },
    /// Start a new chat.
    NewChat,
    /// Show the chat with this id.
    Select(u32),
    /// Send the next lines to this provider.
    Provider(String),
    /// Use this model of the provider (empty: its default).
    Model(String),
    /// Let pictures go to the assistant, or not.
    Pictures(bool),
    /// Keep this API key for the provider chosen.
    SetKey(String),
    /// Forget the provider's key.
    ForgetKey,
    /// Add a folder (`file` false) or a file the programs may read: the
    /// window asks which.
    AddRead { file: bool },
    /// Take a folder or file out of the list (its path).
    RemoveRead(String),
}

/// A provider in the picker: its id and the words shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub id: String,
    pub label: String,
    /// Why it cannot be chosen now (not installed), if so.
    pub missing: Option<String>,
    /// For a service that takes an API key: the key's last characters
    /// and where it comes from (`…abcd`, `keychain`), empty without one.
    /// None: it takes no key.
    pub key: Option<(String, String)>,
}

/// What the panel keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct PanelState {
    /// The line being typed.
    pub input: String,
    /// The providers to choose from.
    pub providers: Vec<Provider>,
    /// The models of the provider chosen (none: no model list).
    pub models: Vec<String>,
    /// The call rows opened by a click.
    pub open: HashSet<String>,
    /// Put the keyboard in the input next frame.
    pub focus_input: bool,
    /// An API key being typed (hidden; cleared once kept).
    pub key_input: String,
}

/// The panel's English words, by key; a window passes its own translator
/// or [`english`].
pub const ENGLISH: &[(&str, &str)] = &[
    ("chat-title", "Chat"),
    ("chat-new", "New chat"),
    (
        "chat-new-tip",
        "Start a new chat; the old one stays in the list",
    ),
    ("chat-pick", "Chat"),
    ("chat-untitled", "New chat"),
    ("chat-provider", "Assistant"),
    ("chat-pictures", "Pictures"),
    ("chat-model", "Model"),
    ("chat-model-default", "Default"),
    (
        "chat-pictures-tip",
        "Send pictures of the view to the assistant when a tool makes one",
    ),
    ("chat-input", "Message"),
    (
        "chat-hint",
        "Ask or tell the assistant (Enter sends, Shift+Enter starts a new line)",
    ),
    ("chat-send", "Send"),
    ("chat-stop", "Stop"),
    (
        "chat-stop-tip",
        "Stop the answer; a call already running finishes",
    ),
    ("chat-working", "The assistant is answering…"),
    ("chat-waiting", "The assistant waits for your answer"),
    (
        "chat-empty",
        "Ask a question or give an order, for example:",
    ),
    ("chat-example-1", "view top; fit"),
    ("chat-example-2", "slice z 0.3; threshold 70"),
    ("chat-tokens", "tokens"),
    ("chat-tokens-in", "in"),
    ("chat-tokens-out", "out"),
    ("chat-ask", "Allow this?"),
    ("chat-once", "Allow once"),
    ("chat-once-tip", "Run this call (Enter)"),
    ("chat-always", "Always allow"),
    (
        "chat-always-tip",
        "Run this call and every later one of its kind in this project (saved in murmel-agents.toml)",
    ),
    ("chat-refuse", "Refuse"),
    (
        "chat-refuse-tip",
        "Do not run it; the assistant is told so (Esc)",
    ),
    ("chat-allowed-once", "allowed once"),
    ("chat-allowed-always", "allowed from now on"),
    ("chat-refused", "refused"),
    ("chat-input-label", "Input"),
    ("chat-result-label", "Result"),
    ("chat-undo-step", "undo step"),
    ("chat-missing", "not available"),
    ("chat-key", "API key"),
    ("chat-key-hint", "Paste your key"),
    ("chat-key-keep", "Keep in keychain"),
    (
        "chat-key-keep-tip",
        "Keep the key in the system's keychain; it never goes into a file or a chat",
    ),
    ("chat-key-forget", "Forget"),
    ("chat-key-forget-tip", "Take the key out of the keychain"),
    ("chat-key-env", "from the environment"),
    ("chat-key-keychain", "in the keychain"),
    ("chat-key-none", "No key yet: the assistant cannot answer"),
    ("chat-cost", "cost"),
    ("chat-read", "Also readable"),
    (
        "chat-read-tip",
        "Folders and files beside the project that the programs may read (never write)",
    ),
    ("chat-read-none", "Only the project folder"),
    ("chat-read-folder", "Add folder…"),
    (
        "chat-read-folder-tip",
        "Let the programs read everything in a folder; the chat sends only names",
    ),
    ("chat-read-file", "Add file…"),
    (
        "chat-read-file-tip",
        "Let the programs read one file (they also see its folder)",
    ),
    ("chat-read-kind-file", "file"),
    ("chat-read-kind-folder", "folder"),
    ("chat-read-remove", "Remove"),
    ("chat-read-remove-tip", "Take this path out of the list"),
    ("kind-look", "look"),
    ("kind-write", "write"),
    ("kind-overwrite", "overwrite or close"),
    ("kind-long", "long job"),
    ("kind-outside", "outside the project"),
];

/// The English words for `key` (the key itself when unknown).
pub fn english(key: &str) -> String {
    ENGLISH
        .iter()
        .find(|(k, _)| *k == key)
        .map_or_else(|| key.to_string(), |(_, v)| (*v).to_string())
}

/// The id of the input, for focus and tests.
pub fn input_id() -> Id {
    Id::unique("murmel-chat-input")
}

/// Draw the chat of `conv` and return what you did.
pub fn show(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    tr: &dyn Fn(&str) -> String,
) -> Vec<Action> {
    let mut out = Vec::new();
    top_row(ui, conv, state, tr, &mut out);
    key_row(ui, conv, state, tr, &mut out);
    read_row(ui, conv, tr, &mut out);
    ui.separator();
    let waiting = conv.waiting().map(|(id, _, _)| id.to_string());
    if let Some(id) = &waiting {
        // Enter allows, Esc refuses: the input is off while a question waits
        let (enter, esc) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if enter {
            out.push(Action::Answer {
                id: id.clone(),
                answer: Answer::Once,
            });
        } else if esc {
            out.push(Action::Answer {
                id: id.clone(),
                answer: Answer::Refuse,
            });
        }
    }
    // the chat takes what the input left last frame: the input's height
    // depends on its rows and the window's fonts, so it is measured, not
    // guessed (a guess cut it off in the standalone window)
    let id = ui.scope_id().with("murmel-chat-input-height");
    let input_h = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(140.0);
    let height = (ui.available_height() - input_h).max(60.0);
    ScrollArea::vertical()
        .id_salt("murmel-chat-entries")
        .max_height(height)
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            entries(ui, conv, state, tr, waiting.as_deref(), &mut out);
        });
    let top = ui.cursor().top();
    ui.separator();
    input_row(ui, conv, state, tr, &mut out);
    let used = (ui.cursor().top() - top).max(0.0);
    if (used - input_h).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
    out
}

/// The rows the input shows at least; a longer message grows it up to
/// [`INPUT_MAX_ROWS`], then it scrolls.
pub const INPUT_ROWS: usize = 4;
pub const INPUT_MAX_ROWS: usize = 12;
/// The space the input's focus line keeps from the scroll area's edge.
const INPUT_INSET: f32 = 4.0;

/// The folders and files beside the project that the programs may read:
/// a closed section with the list and the buttons that add to it.
fn read_row(ui: &mut Ui, conv: &Conversation, tr: &dyn Fn(&str) -> String, out: &mut Vec<Action>) {
    let n = conv.rules.read.len();
    let title = if n == 0 {
        tr("chat-read")
    } else {
        format!("{} ({n})", tr("chat-read"))
    };
    let r = egui::CollapsingHeader::new(title)
        .id_salt("murmel-chat-read")
        .default_open(false)
        .show(ui, |ui| {
            if n == 0 {
                ui.label(RichText::new(tr("chat-read-none")).weak());
            }
            for e in &conv.rules.read {
                let path = e.path.display().to_string();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(if e.file {
                            "chat-read-kind-file"
                        } else {
                            "chat-read-kind-folder"
                        }))
                        .weak(),
                    );
                    ui.label(RichText::new(&path).monospace());
                    let b = ui
                        .small_button(tr("chat-read-remove"))
                        .on_hover_text(tr("chat-read-remove-tip"));
                    b.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("{} {path}", tr("chat-read-remove")),
                        )
                    });
                    if b.clicked() {
                        out.push(Action::RemoveRead(path.clone()));
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .button(tr("chat-read-folder"))
                    .on_hover_text(tr("chat-read-folder-tip"))
                    .clicked()
                {
                    out.push(Action::AddRead { file: false });
                }
                if ui
                    .button(tr("chat-read-file"))
                    .on_hover_text(tr("chat-read-file-tip"))
                    .clicked()
                {
                    out.push(Action::AddRead { file: true });
                }
            });
        });
    r.header_response.on_hover_text(tr("chat-read-tip"));
}

fn top_row(
    ui: &mut Ui,
    conv: &Conversation,
    state: &PanelState,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    ui.horizontal_wrapped(|ui| {
        let title = conv
            .chat()
            .map(|c| c.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| tr("chat-untitled"));
        egui::ComboBox::from_id_salt("murmel-chat-pick")
            .selected_text(title)
            .width(180.0)
            .show_ui(ui, |ui| {
                for c in conv.chats.iter().rev() {
                    let t = if c.title.is_empty() {
                        tr("chat-untitled")
                    } else {
                        c.title.clone()
                    };
                    if ui.selectable_label(c.id == conv.current, t).clicked()
                        && c.id != conv.current
                    {
                        out.push(Action::Select(c.id));
                    }
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("chat-pick")));
        if ui
            .button(tr("chat-new"))
            .on_hover_text(tr("chat-new-tip"))
            .clicked()
        {
            out.push(Action::NewChat);
        }
        if !state.providers.is_empty() {
            let shown = state
                .providers
                .iter()
                .find(|p| p.id == conv.provider)
                .map_or_else(|| conv.provider.clone(), |p| p.label.clone());
            ui.label(tr("chat-provider"));
            egui::ComboBox::from_id_salt("murmel-chat-provider")
                .selected_text(shown)
                .show_ui(ui, |ui| {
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
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("chat-provider"))
                });
        }
        if !state.models.is_empty() {
            let chosen = conv.models.get(&conv.provider).cloned().unwrap_or_default();
            let shown = if chosen.is_empty() {
                tr("chat-model-default")
            } else {
                chosen.clone()
            };
            ui.label(tr("chat-model"));
            egui::ComboBox::from_id_salt("murmel-chat-model")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(chosen.is_empty(), tr("chat-model-default"))
                        .clicked()
                        && !chosen.is_empty()
                    {
                        out.push(Action::Model(String::new()));
                    }
                    for m in &state.models {
                        if ui.selectable_label(*m == chosen, m).clicked() && *m != chosen {
                            out.push(Action::Model(m.clone()));
                        }
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("chat-model"))
                });
        }
        let mut pictures = conv.pictures;
        if ui
            .checkbox(&mut pictures, tr("chat-pictures"))
            .on_hover_text(tr("chat-pictures-tip"))
            .changed()
        {
            out.push(Action::Pictures(pictures));
        }
    });
}

/// The API key of the provider chosen, for a service that takes one.
fn key_row(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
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
                .desired_width(180.0);
            let r = ui.add(edit);
            r.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, tr("chat-key"))
            });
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
        ui.label(
            RichText::new(tr("chat-key-none"))
                .small()
                .color(ui.visuals().weak_text_color()),
        );
    }
}

fn entries(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    tr: &dyn Fn(&str) -> String,
    waiting: Option<&str>,
    out: &mut Vec<Action>,
) {
    let Some(chat) = conv.chat().filter(|c| !c.entries.is_empty()) else {
        ui.add_space(8.0);
        ui.label(RichText::new(tr("chat-empty")).color(ui.visuals().weak_text_color()));
        for k in ["chat-example-1", "chat-example-2"] {
            let line = tr(k);
            if ui.link(line.clone()).clicked() {
                state.input = line;
                state.focus_input = true;
            }
        }
        return;
    };
    for e in &chat.entries {
        match e {
            Entry::User { text } => {
                ui.add_space(6.0);
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    let fill = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
                    Frame::new()
                        .fill(fill)
                        .corner_radius(8.0)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width() * 0.85);
                            ui.label(text);
                        });
                });
            }
            Entry::Assistant { text } => {
                ui.add_space(4.0);
                markdown(ui, text);
            }
            Entry::Call {
                id,
                tool,
                input,
                state: s,
                summary,
                result,
                seconds,
                step,
                ..
            } => call_row(
                ui,
                state,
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
                },
            ),
            Entry::Ask {
                id,
                tool,
                kind,
                why,
                answer,
            } => {
                let open = answer.is_none() && waiting == Some(id.as_str());
                ask_card(
                    ui,
                    tr,
                    id,
                    tool,
                    &tr(&format!("kind-{}", kind.id())),
                    why,
                    *answer,
                    open,
                    out,
                );
            }
            Entry::Note { text, problem } => {
                let color = if *problem {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.label(RichText::new(text).italics().color(color));
            }
        }
    }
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
}

/// The colour of a call's state, and whether its dot is hollow.
fn mark(ui: &Ui, s: CallState) -> (Color32, bool) {
    let v = ui.visuals();
    match s {
        CallState::Waiting => (v.warn_fg_color, false),
        CallState::Running => (v.weak_text_color(), true),
        CallState::Finished => (v.selection.bg_fill, false),
        CallState::Failed => (v.error_fg_color, false),
        CallState::Refused => (v.weak_text_color(), true),
    }
}

/// A call as one compact row; a click opens its input and result. The
/// state is a painted dot (no glyph: the window's fonts may not have
/// one, and a screen reader reads the summary).
fn call_row(ui: &mut Ui, state: &mut PanelState, tr: &dyn Fn(&str) -> String, c: CallRow<'_>) {
    let open = state.open.contains(c.id);
    let mut line = c.tool.to_string();
    if !c.summary.is_empty() {
        line.push_str("  ·  ");
        line.push_str(c.summary);
    }
    let r = ui
        .horizontal(|ui| {
            if c.state == CallState::Running {
                ui.add(egui::Spinner::new().size(10.0));
            } else {
                let (color, hollow) = mark(ui, c.state);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                let p = ui.painter();
                if hollow {
                    p.circle_stroke(rect.center(), 4.0, egui::Stroke::new(1.5, color));
                } else {
                    p.circle_filled(rect.center(), 4.0, color);
                }
            }
            let r = ui.add(
                egui::Button::new(RichText::new(line).small().monospace())
                    .frame(false)
                    .selected(open)
                    .wrap_mode(egui::TextWrapMode::Truncate),
            );
            if c.seconds >= 0.05 {
                ui.label(
                    RichText::new(format!("{:.1} s", c.seconds))
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
            }
            r
        })
        .inner;
    if r.clicked() {
        if open {
            state.open.remove(c.id);
        } else {
            state.open.insert(c.id.to_string());
        }
    }
    if open {
        Frame::group(ui.style()).show(ui, |ui| {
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
                        .color(ui.visuals().weak_text_color()),
                );
            }
        });
    }
}

/// JSON for people, cut when long.
fn pretty(v: &Value) -> String {
    let s = serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string());
    const MAX: usize = 4000;
    if s.chars().count() <= MAX {
        s
    } else {
        let cut: String = s.chars().take(MAX).collect();
        format!("{cut}\n…")
    }
}

#[allow(clippy::too_many_arguments)]
fn ask_card(
    ui: &mut Ui,
    tr: &dyn Fn(&str) -> String,
    id: &str,
    tool: &str,
    kind: &str,
    why: &str,
    answer: Option<Answer>,
    open: bool,
    out: &mut Vec<Action>,
) {
    if !open {
        let said = match answer {
            Some(Answer::Once) => tr("chat-allowed-once"),
            Some(Answer::Always) => tr("chat-allowed-always"),
            Some(Answer::Refuse) | None => tr("chat-refused"),
        };
        ui.label(
            RichText::new(format!("{tool}: {said}"))
                .small()
                .color(ui.visuals().weak_text_color()),
        );
        return;
    }
    let stroke = egui::Stroke::new(1.5, ui.visuals().warn_fg_color);
    Frame::group(ui.style()).stroke(stroke).show(ui, |ui| {
        ui.label(RichText::new(tr("chat-ask")).strong());
        ui.label(RichText::new(format!("{tool}  ({kind})")).monospace());
        if !why.is_empty() {
            ui.label(why);
        }
        ui.horizontal(|ui| {
            if ui
                .button(tr("chat-once"))
                .on_hover_text(tr("chat-once-tip"))
                .clicked()
            {
                out.push(Action::Answer {
                    id: id.into(),
                    answer: Answer::Once,
                });
            }
            if ui
                .button(tr("chat-always"))
                .on_hover_text(tr("chat-always-tip"))
                .clicked()
            {
                out.push(Action::Answer {
                    id: id.into(),
                    answer: Answer::Always,
                });
            }
            if ui
                .button(tr("chat-refuse"))
                .on_hover_text(tr("chat-refuse-tip"))
                .clicked()
            {
                out.push(Action::Answer {
                    id: id.into(),
                    answer: Answer::Refuse,
                });
            }
        });
    });
}

fn input_row(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    tr: &dyn Fn(&str) -> String,
    out: &mut Vec<Action>,
) {
    let busy = conv.busy();
    let status = if conv.waiting().is_some() {
        Some(tr("chat-waiting"))
    } else if busy {
        Some(tr("chat-working"))
    } else {
        None
    };
    ui.horizontal(|ui| {
        if let Some(s) = status {
            if busy && conv.waiting().is_none() {
                ui.spinner();
            }
            ui.label(RichText::new(s).small());
        }
        if let Some(c) = conv.chat().filter(|c| c.tokens_in + c.tokens_out > 0) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let cost = if c.cost_usd > 0.0 {
                    let cap = if conv.cost_cap_usd > 0.0 {
                        format!(" / ${:.2}", conv.cost_cap_usd)
                    } else {
                        String::new()
                    };
                    format!(", {} ${:.3}{cap}", tr("chat-cost"), c.cost_usd)
                } else {
                    String::new()
                };
                ui.label(
                    RichText::new(format!(
                        "{} {} {}, {} {}{cost}",
                        tr("chat-tokens"),
                        c.tokens_in,
                        tr("chat-tokens-in"),
                        c.tokens_out,
                        tr("chat-tokens-out")
                    ))
                    .small()
                    .color(ui.visuals().weak_text_color()),
                );
            });
        }
    });
    ui.horizontal_top(|ui| {
        let w = ui.available_width() - 70.0;
        let edit = TextEdit::multiline(&mut state.input)
            .id(input_id())
            .hint_text(tr("chat-hint"))
            .desired_rows(INPUT_ROWS)
            .desired_width(w.max(80.0))
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
        let row = ui.text_style_height(&egui::TextStyle::Body);
        // the scroll area clips what it holds: the input's focus line sits
        // inside a margin so it is never cut off, nor slides under the edge
        let r = ScrollArea::vertical()
            .id_salt("murmel-chat-input-scroll")
            .max_height(row * INPUT_MAX_ROWS as f32 + 2.0 * INPUT_INSET + 8.0)
            .max_width(w.max(80.0) + 2.0 * INPUT_INSET + 8.0)
            .auto_shrink([true, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::same(INPUT_INSET as i8))
                    .show(ui, |ui| ui.add_enabled(!busy, edit))
                    .inner
            })
            .inner;
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, !busy, tr("chat-input")));
        // the input is off while the assistant answers: the keyboard
        // goes back to it once it is on again
        if state.focus_input && !busy {
            r.request_focus();
            state.focus_input = false;
        }
        let enter = r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        if busy {
            if ui
                .button(tr("chat-stop"))
                .on_hover_text(tr("chat-stop-tip"))
                .clicked()
            {
                out.push(Action::Stop);
            }
        } else {
            let can = !state.input.trim().is_empty();
            let send = ui
                .add_enabled(can, egui::Button::new(tr("chat-send")))
                .clicked();
            if can && (send || enter) {
                out.push(Action::Send(state.input.trim().to_string()));
                state.input.clear();
                state.focus_input = true;
            }
        }
    });
}

/// The Markdown models write, drawn simply: `#` headings, `-`/`*` and
/// numbered lists, fenced code, and **bold** and `code` spans.
pub fn markdown(ui: &mut Ui, text: &str) {
    let mut code: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some(block) => {
                    Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new(block.trim_end()).monospace().small());
                    });
                }
                None => code = Some(String::new()),
            }
            continue;
        }
        if let Some(block) = code.as_mut() {
            block.push_str(line);
            block.push('\n');
            continue;
        }
        let t = line.trim_end();
        if t.trim().is_empty() {
            ui.add_space(4.0);
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            ui.label(RichText::new(t[hashes..].trim()).strong().size(15.0));
            continue;
        }
        let body = t.trim_start();
        let indent = (t.len() - body.len()) as f32 * 4.0;
        let (lead, rest) =
            if let Some(r) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
                ("•".to_string(), r)
            } else if let Some((n, r)) = numbered(body) {
                (format!("{n}."), r)
            } else {
                (String::new(), body)
            };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if !lead.is_empty() {
                ui.add_space(indent);
                ui.label(format!("{lead}  "));
            }
            for (s, kind) in spans(rest) {
                let r = match kind {
                    SpanKind::Plain => RichText::new(s),
                    SpanKind::Bold => RichText::new(s).strong(),
                    SpanKind::Code => RichText::new(s).monospace(),
                };
                ui.label(r);
            }
        });
    }
    if let Some(block) = code {
        ui.label(RichText::new(block.trim_end()).monospace().small());
    }
}

/// `12. rest` as (12, rest).
fn numbered(s: &str) -> Option<(&str, &str)> {
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    s[digits..].strip_prefix(". ").map(|r| (&s[..digits], r))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SpanKind {
    Plain,
    Bold,
    Code,
}

/// A line cut into plain, **bold** and `code` pieces.
fn spans(s: &str) -> Vec<(String, SpanKind)> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let bold = rest.find("**");
        let code = rest.find('`');
        let (at, mark, kind) = match (bold, code) {
            (Some(b), Some(c)) if c < b => (c, "`", SpanKind::Code),
            (Some(b), _) => (b, "**", SpanKind::Bold),
            (None, Some(c)) => (c, "`", SpanKind::Code),
            (None, None) => break,
        };
        let after = &rest[at + mark.len()..];
        let Some(end) = after.find(mark) else { break };
        if at > 0 {
            out.push((rest[..at].to_string(), SpanKind::Plain));
        }
        out.push((after[..end].to_string(), kind));
        rest = &after[end + mark.len()..];
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), SpanKind::Plain));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_find_bold_and_code() {
        let s = spans("fit **the** view with `view.fit` now");
        assert_eq!(
            s,
            vec![
                ("fit ".into(), SpanKind::Plain),
                ("the".into(), SpanKind::Bold),
                (" view with ".into(), SpanKind::Plain),
                ("view.fit".into(), SpanKind::Code),
                (" now".into(), SpanKind::Plain),
            ]
        );
        // an open mark stays text
        assert_eq!(spans("a ** b"), vec![("a ** b".into(), SpanKind::Plain)]);
    }

    #[test]
    fn every_kind_has_words() {
        use crate::policy::Kind;
        for k in [
            Kind::Look,
            Kind::Write,
            Kind::Overwrite,
            Kind::Long,
            Kind::Outside,
        ] {
            let key = format!("kind-{}", k.id());
            assert_ne!(english(&key), key);
        }
    }

    #[test]
    fn numbers_lead_lists() {
        assert_eq!(numbered("3. go"), Some(("3", "go")));
        assert_eq!(numbered("2026 was"), None);
    }
}
