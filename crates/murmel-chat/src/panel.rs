//! The chat panel, drawn with egui, for MurmelCraft's window and the
//! standalone chat window alike (the maintainer's cards of 2026-12-09:
//! "the chat might be one of the main interaction sites").
//!
//! The layout: a side panel in the model tree's look (Chats, Folders and
//! files, Programs under tinted header bands) beside the conversation
//! and the message box. In a narrow panel the side panel folds away and
//! opens over the conversation. The conversation scrolls alone; the
//! message box keeps its frame and scrolls its text inside.
//!
//! The panel only draws: it reads a [`Conversation`] and returns what you
//! did as [`Action`]s. MurmelCraft turns each action into a `chat.*` tool
//! call, so it is journaled and scriptable like every other change; the
//! standalone window applies them directly. Words come through a
//! translator, colours from the window's tokens ([`Look`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use egui::{Id, Key, Modifiers, Rect, Sense, Ui, vec2};

use crate::conversation::Conversation;
use crate::model::Answer;

mod composer;
pub mod logos;
pub mod look;
mod markdown;
mod side;
mod talk;

pub use logos::Logos;
pub use look::{Bands, Look};
pub use markdown::markdown;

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
    /// Let the assistant search the web, or not.
    Web(bool),
    /// Move the chat into a window of its own (true) or dock it back.
    OwnWindow(bool),
    /// How large the conversation's text is.
    TextSize(crate::model::TextSize),
    /// Keep this API key for the provider chosen.
    SetKey(String),
    /// Forget the provider's key.
    ForgetKey,
    /// Add a folder (`file` false) or a file the programs may read: the
    /// window asks which. `attach` also names it in the message being
    /// written (the paperclip of the message box).
    AddRead { file: bool, attach: bool },
    /// Take a folder or file out of the list (its path).
    RemoveRead(String),
    /// Choose the project folder (the standalone window).
    ChooseProject,
    /// End a job in the background, by its id.
    StopJob(String),
    /// Choose the Python that runs the scripts (true: with a dialog;
    /// false: automatic again).
    Python(bool),
    /// Light theme or dark (the standalone window).
    ToggleTheme,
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

/// How a program is doing, for its dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Ready.
    Ok,
    /// At work, or it needs a look.
    Busy,
    /// Not found or not running.
    Off,
}

/// A program in the Programs rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// Its tool prefix (`murmel`, `kofl`, `foehn`), which finds its logo.
    pub prefix: String,
    pub name: String,
    /// What it can do now, in a few words.
    pub state: String,
    pub tone: Tone,
}

/// Draws a busy indicator into a rectangle; the number is how far the
/// work is, where that is known.
pub type PaintBusy<'a> = dyn Fn(&egui::Ui, egui::Rect, Option<f32>) + 'a;

/// What the window tells the panel each frame.
pub struct View<'a> {
    pub look: Look,
    /// The project folder: read and, in its
    /// [`crate::policy::WRITE_FOLDERS`], written.
    pub project: Option<&'a Path>,
    /// Whether the project row offers another folder.
    pub choose_project: bool,
    pub programs: &'a [Program],
    pub logos: &'a Logos,
    /// The program of a tool without a prefix (`murmel` in MurmelCraft's
    /// window).
    pub home: &'a str,
    /// Problems to show above the message box.
    pub notices: &'a [String],
    /// Whether Settings offers the light and dark theme.
    pub theme_switch: bool,
    /// The chat can move into a window of its own and dock back
    /// (MurmelCraft's window; the maintainer's card of 2026-12-09):
    /// whether it is in its own window now. None: no such button.
    pub own: Option<bool>,
    /// Draws the window's own busy indicator into a square while the
    /// assistant works, given how far its job is when a program says so
    /// (MurmelCraft's beer glass). None: egui's spinner.
    pub busy: Option<&'a PaintBusy<'a>>,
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
    /// The steps boxes you opened or folded yourself (by their first
    /// call's id); the others are open while they run.
    pub steps: HashMap<String, bool>,
    /// Put the keyboard in the input next frame.
    pub focus_input: bool,
    /// An API key being typed (hidden; cleared once kept).
    pub key_input: String,
    /// The files and folders named in the message being written.
    pub attached: Vec<PathBuf>,
    /// The side panel folded away in a wide window.
    pub side_folded: bool,
    /// The side panel open over the conversation in a narrow one.
    pub side_open: bool,
    /// The settings rows at the foot of the side panel shown.
    pub settings_open: bool,
    /// What the rows of Folders and files say about a path (size or
    /// number of entries), looked up once.
    pub info: HashMap<PathBuf, String>,
}

impl PanelState {
    /// Name `path` in the message being written (once).
    pub fn attach(&mut self, path: PathBuf) {
        if !self.attached.contains(&path) {
            self.attached.push(path);
        }
        self.focus_input = true;
    }
}

/// The panel's English words, by key; a window passes its own translator
/// or [`english`].
pub const ENGLISH: &[(&str, &str)] = &[
    ("chat-title", "Chat"),
    ("chat-chats", "Chats"),
    ("chat-new", "New chat"),
    (
        "chat-new-tip",
        "Start a new chat; the old one stays in the list",
    ),
    ("chat-untitled", "New chat"),
    ("chat-own", "Move the chat into a window of its own"),
    ("chat-dock", "Dock the chat in the window again"),
    ("chat-side-hide", "Hide the side panel"),
    ("chat-side-show", "Show chats, folders and programs"),
    ("chat-files-band", "Folders and files"),
    ("chat-files-add", "Add a folder or a file"),
    ("chat-files", "files"),
    ("chat-gone", "not found"),
    ("chat-project", "Project folder"),
    ("chat-project-tag", "project"),
    (
        "chat-project-tip",
        "The chat reads here and writes in its meshes, runs, exports, scripts and cases folders",
    ),
    ("chat-project-none", "No project folder"),
    (
        "chat-project-none-tip",
        "The chat needs a project folder: it reads there and writes in its meshes, runs, exports, scripts and cases folders. Click to choose one",
    ),
    ("chat-read-folder", "Add folder…"),
    (
        "chat-read-folder-tip",
        "Let the programs read everything in a folder; the chat hands them only names, never the files",
    ),
    ("chat-read-file", "Add file…"),
    (
        "chat-read-file-tip",
        "Let the programs read one file; the chat hands them only its name",
    ),
    ("chat-read-remove", "Remove"),
    (
        "chat-drop-hint",
        "Drop files and folders into the chat to let the programs read them. They are never changed.",
    ),
    ("chat-drop-now", "Drop to add to Folders and files"),
    ("chat-attach", "Attach a folder or a file"),
    ("chat-detach", "Take out of the message"),
    ("chat-programs", "Programs"),
    (
        "chat-programs-tip",
        "What this program can do for the chat right now",
    ),
    ("chat-settings", "Chat settings"),
    (
        "chat-settings-tip",
        "Pictures, web search, the API key and the theme",
    ),
    ("chat-theme-light", "Light theme"),
    ("chat-theme-dark", "Dark theme"),
    ("chat-provider", "Assistant"),
    ("chat-provider-tip", "Choose the assistant and its model"),
    ("chat-pictures", "Send pictures"),
    ("chat-project-choose", "Choose a project folder…"),
    (
        "chat-project-why",
        "Without one the assistant can neither write files nor use KoflCraft and FoehnCraft.",
    ),
    ("tool-files-write", "Write a file"),
    ("tool-files-edit", "Change a file"),
    ("tool-files-read", "Read a file"),
    ("tool-files-list", "Look into a folder"),
    ("tool-files-starter", "Take a starter file"),
    ("chat-copy", "Copy"),
    ("chat-job-stop", "End this job"),
    (
        "chat-job-tip",
        "Runs in the background. You can keep writing; the assistant is told when it ends and goes on",
    ),
    ("tool-jobs-list", "Look at the running jobs"),
    ("tool-jobs-stop", "End a job"),
    ("chat-file-becomes", "becomes"),
    ("chat-web", "Search the web"),
    (
        "chat-web-tip",
        "Let the assistant search the web and read pages; each search shows as a step with its pages as links",
    ),
    (
        "chat-web-none",
        "This assistant has no web search. Claude Code, Codex, the Claude API and the OpenAI API have one",
    ),
    ("chat-web-is-on", "Web search is on. Click to switch it off"),
    (
        "chat-web-is-off",
        "Web search is off. Click to switch it on",
    ),
    ("chat-web-pages", "Pages"),
    ("tool-web-search", "Search the web"),
    ("tool-web-open", "Read a web page"),
    ("chat-text-size", "Text size"),
    (
        "chat-text-size-tip",
        "How large the conversation and the message box are written",
    ),
    ("chat-text-small", "Small"),
    ("chat-text-normal", "Normal"),
    ("chat-text-large", "Large"),
    ("chat-model", "Model"),
    ("chat-model-default", "Default"),
    (
        "chat-pictures-tip",
        "Send pictures of the view to the assistant when a tool makes one",
    ),
    ("chat-input", "Message"),
    ("chat-hint", "Ask, or drop files and folders here…"),
    ("chat-keys", "Ctrl+Enter sends · Enter starts a new line"),
    ("chat-keys-mac", "Cmd+Enter sends · Enter starts a new line"),
    ("chat-keys-send", "Ctrl+Enter sends"),
    ("chat-keys-send-mac", "Cmd+Enter sends"),
    ("chat-send", "Send"),
    ("chat-stop", "Stop"),
    (
        "chat-stop-tip",
        "Stop the answer; a call already running finishes",
    ),
    ("chat-working", "The assistant is answering…"),
    ("chat-waiting", "The assistant waits for your answer"),
    (
        "chat-empty-title",
        "Ask MurmelCraft, KoflCraft and FoehnCraft",
    ),
    (
        "chat-empty",
        "Ask a question or give an order, for example:",
    ),
    ("chat-example-1", "view top; fit"),
    ("chat-example-2", "slice z 0.3; threshold 70"),
    (
        "chat-ask-example-1",
        "Open the newest mesh and show me its worst cells",
    ),
    (
        "chat-ask-example-2",
        "Mesh the STL I dropped in with five prism layers",
    ),
    ("chat-ask-example-3", "Compare the last two runs"),
    ("chat-row-attach", "Click to name it in your message"),
    ("chat-attach-this", "Name in the message:"),
    ("chat-tokens", "tokens"),
    ("chat-tokens-in", "in"),
    ("chat-tokens-out", "out"),
    ("chat-step", "step"),
    ("chat-steps", "steps"),
    ("chat-steps-running", "running"),
    ("chat-steps-waiting", "waiting for you"),
    ("chat-asks-first", "asks first"),
    ("chat-ask", "Allow"),
    ("chat-ask-keys", "Enter allows · Esc refuses"),
    ("chat-once", "Allow once"),
    ("chat-once-tip", "Run this call (Enter)"),
    ("chat-always", "Always allow"),
    (
        "chat-always-tip",
        "Run this call and every later one of its kind in this project (saved in murmel-agents.toml)",
    ),
    ("chat-python-once", "Run once"),
    ("chat-python-always", "Allow scripts in this chat"),
    (
        "chat-python-always-tip",
        "Run this script and every later one of this chat without asking. Each runs in the fence: it reads the project, writes only in its folders and has no network. A new chat asks again",
    ),
    (
        "chat-python-fenced",
        "Fenced in: it reads the project and the folders you added, writes only in the project's folders for the chat, no network.",
    ),
    (
        "chat-python-open",
        "NOT fenced in: this computer has no fence for scripts, so it can do whatever you can. Read it first.",
    ),
    ("chat-python", "Python for scripts"),
    (
        "chat-python-tip",
        "Which Python runs the assistant's scripts. Automatic: the project's .venv, else the first Python found on this computer",
    ),
    ("chat-python-auto", "automatic"),
    ("chat-python-choose", "Choose…"),
    ("tool-python-run", "Run a Python script"),
    ("tool-python-info", "Look for Python and its packages"),
    ("tool-python-install", "Install Python packages"),
    ("chat-output-label", "Output"),
    ("chat-read-always", "Add its folder for good"),
    (
        "chat-read-always-tip",
        "Run this call and add the folder of the path to Folders and files: the programs may read everything in it from now on (saved in murmel-agents.toml)",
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
    ("chat-program-here", "this window"),
    ("chat-program-ready", "ready"),
    ("chat-program-found", "starts with the first line"),
    ("chat-program-missing", "not installed"),
    ("kind-look", "look"),
    ("kind-write", "write"),
    ("kind-overwrite", "overwrite or close"),
    ("kind-long", "long job"),
    ("kind-python", "Python"),
    ("kind-outside", "outside your folders"),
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

/// The side panel's width, and the panel width from which it shows
/// beside the conversation.
pub const SIDE_WIDTH: f32 = 250.0;
pub const WIDE_FROM: f32 = 640.0;

/// Draw the chat of `conv` in all the room `ui` has left and return what
/// you did. The window gives the panel a frame without margins: the
/// panel paints its own grounds to the edges.
pub fn show(
    ui: &mut Ui,
    conv: &Conversation,
    state: &mut PanelState,
    view: &View<'_>,
    tr: &dyn Fn(&str) -> String,
) -> Vec<Action> {
    let mut out = Vec::new();
    // the panel's own spacing, whatever the window's style: both windows
    // show the same chat
    let sp = ui.spacing_mut();
    sp.item_spacing = vec2(8.0, 6.0);
    sp.button_padding = vec2(8.0, 3.0);
    sp.interact_size.y = 24.0;
    let whole = ui.available_rect_before_wrap();
    ui.allocate_rect(whole, Sense::hover());
    ui.painter().rect_filled(whole, 0.0, view.look.panel);

    let waiting = conv.waiting().map(|(id, _, _)| id.to_string());
    if let Some(id) = &waiting {
        // Enter allows, Esc refuses: the input is off while a question waits
        let (enter, esc) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if enter || esc {
            out.push(Action::Answer {
                id: id.clone(),
                answer: if enter { Answer::Once } else { Answer::Refuse },
            });
        }
    }

    let wide = whole.width() >= WIDE_FROM;
    let side_beside = wide && !state.side_folded;
    let side_over = !wide && state.side_open;
    if wide {
        state.side_open = false;
    }
    if side_over {
        // the drawer of a narrow panel: the side panel takes the room
        look::child(ui, whole, |ui| {
            side::show(ui, conv, state, view, tr, true, &mut out);
        });
        return out;
    }
    let mut main = whole;
    if side_beside {
        let side = Rect::from_min_size(whole.min, vec2(SIDE_WIDTH, whole.height()));
        main.min.x = side.max.x;
        look::child(ui, side, |ui| {
            side::show(ui, conv, state, view, tr, false, &mut out);
        });
        ui.painter().vline(
            side.right(),
            side.y_range(),
            egui::Stroke::new(1.0, view.look.line),
        );
    }

    // the head: the chat's name, what it cost, a new chat
    let head = Rect::from_min_size(main.min, vec2(main.width(), talk::HEAD));
    look::child(ui, head, |ui| {
        talk::head(ui, conv, state, view, tr, !side_beside, &mut out);
    });
    ui.painter().hline(
        head.x_range(),
        head.bottom(),
        egui::Stroke::new(1.0, view.look.line),
    );

    // the foot (a question, the notices, the message box) is as high as
    // its content: measured last frame, so the conversation takes
    // exactly the rest and the two never overlap
    let id = ui.scope_id().with("murmel-chat-foot-height");
    let foot_h = ui
        .data(|d| d.get_temp::<f32>(id))
        .unwrap_or(150.0)
        .min((main.height() - talk::HEAD - 60.0).max(80.0));
    let foot = Rect::from_min_max(egui::pos2(main.left(), main.bottom() - foot_h), main.max);
    let body = Rect::from_min_max(
        egui::pos2(main.left(), head.bottom() + 1.0),
        foot.left_top() + vec2(main.width(), 0.0),
    );
    look::child(ui, body, |ui| {
        talk::show(ui, conv, state, view, tr, waiting.as_deref(), &mut out);
    });
    let ((), used) = look::child(ui, foot, |ui| {
        composer::foot(ui, conv, state, view, tr, waiting.as_deref(), &mut out);
    });
    if (used.height() - foot_h).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used.height()));
        ui.ctx().request_repaint();
    }
    out
}

/// The rows the input shows at least; a longer message grows it up to
/// [`INPUT_MAX_ROWS`], then its text scrolls inside the box.
pub const INPUT_ROWS: usize = 4;
pub const INPUT_MAX_ROWS: usize = 12;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_words() {
        use crate::policy::Kind;
        for k in [
            Kind::Look,
            Kind::Write,
            Kind::Overwrite,
            Kind::Long,
            Kind::Python,
            Kind::Outside,
        ] {
            let key = format!("kind-{}", k.id());
            assert_ne!(english(&key), key);
        }
    }
}
