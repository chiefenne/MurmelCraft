//! The chat panel of the window (Shift + S): the shared panel of crate
//! murmel-chat, its actions turned into `chat.*` tool calls, and the
//! assistant's calls run every frame the way the window's own clicks run
//! (`call_envelope`), so the view flies, errors show and each change is
//! an undo step.

use murmel_chat::panel::{self, Action, Provider};
use murmel_chat::{Outcome, Roots, ToolHost, ToolInfo};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::focus::Region;

/// The assistant's calls go through the window.
struct WindowHost<'a> {
    app: &'a mut MurmelApp,
    provider: String,
    /// The folders and files beside the project it may read.
    extra: Vec<std::path::PathBuf>,
}

impl ToolHost for WindowHost<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        // the conversation is out of the session while it runs: the
        // provider was kept aside
        murmel_tools::chat::tools_for(&self.provider, &self.app.session, &self.extra)
    }

    fn call_later(
        &mut self,
        tool: &str,
        input: &Value,
        yours: bool,
    ) -> Option<murmel_chat::Deferred> {
        murmel_tools::chat::call_later(tool, input, yours)
    }

    fn roots(&self) -> Roots {
        Roots {
            extra: self.extra.clone(),
            ..self.app.session.chat_roots()
        }
    }

    fn call(&mut self, tool: &str, input: Value) -> Outcome {
        let (input, shot) = murmel_tools::chat::prepare(tool, input);
        // a picture without a size is taken at the viewport's size
        let input = self.app.agent_input(tool, input);
        let steps = self.app.session.journal.undo.len();
        let e = self.app.call_envelope(tool, input);
        let now = self.app.session.journal.undo.len();
        murmel_tools::chat::outcome(&e, shot, (now > steps).then_some(now))
    }
}

impl MurmelApp {
    /// Open or close the chat panel; opening puts the keyboard in it.
    pub(crate) fn toggle_chat(&mut self) {
        self.show_chat = !self.show_chat;
        self.chat_state.focus_input = self.show_chat;
        if self.show_chat {
            self.find_providers();
        }
    }

    /// The assistants and why one cannot be used now (looked for when
    /// the panel opens: finding Claude Code reads folders).
    fn find_providers(&mut self) {
        self.chat_state.providers = murmel_tools::chat::PROVIDERS
            .iter()
            .map(|(id, label)| Provider {
                id: (*id).to_string(),
                label: (*label).to_string(),
                missing: murmel_tools::chat::choice_problem(id),
                key: murmel_tools::chat::key_shown(id),
            })
            .collect();
        self.find_models();
    }

    /// The models of the assistant chosen (a quick request to the local
    /// servers on this computer for a local model).
    fn find_models(&mut self) {
        let v = murmel_tools::chat::models_of(
            &self.session.chat.provider,
            &self.session.chat.local_url,
        );
        self.chat_state.models = v["models"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
    }

    /// Take what the assistant sent and run its calls.
    pub(crate) fn pump_chat(&mut self, ctx: &egui::Context) {
        if !self.chat_wake {
            let c = ctx.clone();
            self.session
                .chat
                .set_wake(std::sync::Arc::new(move || c.request_repaint()));
            self.chat_wake = true;
        }
        if !self.session.chat.busy() {
            return;
        }
        let provider = self.session.chat.provider.clone();
        let extra = self.session.chat.rules.read_paths();
        let mut conv = std::mem::take(&mut self.session.chat);
        conv.pump(&mut WindowHost {
            app: self,
            provider,
            extra,
        });
        // a call may have loaded a session with chats of its own: the
        // conversation under way stays
        self.session.chat = conv;
        if self.session.chat.busy() {
            // the brain's thread wakes the window when it sends; this
            // keeps the spinner turning between
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// The words of the panel: the window's translations, the shared
    /// English where a key is missing.
    fn chat_words(&self, key: &str) -> String {
        let s = self.i18n.tr(key);
        if s == key { panel::english(key) } else { s }
    }

    pub(crate) fn chat_panel(&mut self, ui: &mut egui::Ui) {
        if self.chat_state.providers.is_empty() {
            self.find_providers();
        }
        let mut state = std::mem::take(&mut self.chat_state);
        let actions = panel::show(ui, &self.session.chat, &mut state, &|k| self.chat_words(k));
        self.chat_state = state;
        if !self.session.chat.busy() {
            self.focus.offer_id(Region::Chat, panel::input_id());
        }
        for a in actions {
            let (tool, input) = match a {
                Action::Send(text) => ("chat.send", json!({"text": text})),
                Action::Stop => ("chat.stop", json!({})),
                Action::Answer { id, answer } => {
                    ("chat.answer", json!({"call": id, "answer": answer}))
                }
                Action::NewChat => ("chat.new", json!({})),
                Action::Select(id) => ("chat.select", json!({"id": id})),
                Action::Provider(p) => ("settings.set_chat", json!({"provider": p})),
                Action::Model(m) => ("settings.set_chat", json!({"model": m})),
                Action::Pictures(on) => ("settings.set_chat", json!({"pictures": on})),
                Action::SetKey(key) => (
                    "chat.set_key",
                    json!({"provider": self.session.chat.provider, "key": key}),
                ),
                Action::ForgetKey => (
                    "chat.forget_key",
                    json!({"provider": self.session.chat.provider}),
                ),
                Action::AddRead { file } => {
                    let mut d = rfd::FileDialog::new();
                    if let Some(h) = self.session.chat_roots().home {
                        d = d.set_directory(h);
                    }
                    let picked = if file { d.pick_file() } else { d.pick_folder() };
                    match picked {
                        Some(p) => ("chat.allow_read", json!({"path": p})),
                        None => continue,
                    }
                }
                Action::RemoveRead(p) => ("chat.forget_read", json!({"path": p})),
            };
            let key_changed = matches!(tool, "chat.set_key" | "chat.forget_key");
            let provider_changed = tool == "settings.set_chat" && input.get("provider").is_some();
            let e = self.call_envelope(tool, input);
            if provider_changed {
                self.find_models();
            }
            if key_changed {
                self.find_providers();
            }
            if !e.ok()
                && let Some(d) = e.diagnostics.first()
            {
                self.set_error(Some(d.clone()));
            }
        }
    }
}
