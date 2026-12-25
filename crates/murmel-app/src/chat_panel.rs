//! The chat panel of the window (Shift + S): the shared panel of crate
//! murmel-chat, its actions turned into `chat.*` tool calls, and the
//! assistant's calls run every frame the way the window's own clicks run
//! (`call_envelope`), so the view flies, errors show and each change is
//! an undo step.

use std::path::PathBuf;

use murmel_chat::panel::{self, Action, Bands, Logos, Look, Program, Provider, Tone, View};
use murmel_chat::{Outcome, Roots, ToolHost, ToolInfo};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::focus::Region;
use crate::style::color;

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
        self.app
            .call_for_chat(tool, input)
            .or_else(|| murmel_tools::chat::call_later(tool, input, yours))
    }

    fn roots(&self) -> Roots {
        Roots {
            extra: self.extra.clone(),
            ..self.app.session.chat_roots()
        }
    }

    fn grant_read(&mut self, paths: &[std::path::PathBuf]) {
        murmel_tools::chat::grant_read(paths);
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

    /// Move the chat into a window of its own, for a second screen, or
    /// dock it at the right again (the maintainer's card of 2026-12-09).
    pub(crate) fn chat_own_window(&mut self, own: bool) {
        self.chat_own = own;
        if !self.show_chat {
            self.toggle_chat();
        }
        self.chat_state.focus_input = true;
    }

    /// The chat in its own window: a second window of the system where
    /// the backend can open one, else a window inside this one. Closing
    /// it docks the chat again. Files dropped on it go to the chat.
    pub(crate) fn chat_window(&mut self, ctx: &egui::Context) {
        let p = self.palette(ctx).clone();
        let title = self.chat_words("cmd-chat-window");
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([820.0, 720.0])
            .with_min_inner_size([380.0, 360.0])
            .with_drag_and_drop(true);
        let id = egui::ViewportId::from_hash_of("murmel-chat-window");
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            let ctx = ui.ctx().clone();
            if class == egui::ViewportClass::EmbeddedWindow {
                // egui's own window frames it; give the chat its room
                ui.set_min_size(egui::vec2(480.0, 520.0));
                self.chat_panel(ui);
            } else {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(color(p.bg_panel)))
                    .show(ui, |ui| self.chat_panel(ui));
                let dropped: Vec<PathBuf> = ctx.input(|i| {
                    i.raw
                        .dropped_files
                        .iter()
                        .map(|f| f.path().to_path_buf())
                        .filter(|p| !p.as_os_str().is_empty())
                        .collect()
                });
                if !dropped.is_empty() {
                    self.chat_add_paths(dropped, true);
                }
            }
            if ctx.input(|i| i.viewport().close_requested()) {
                self.chat_own = false;
            }
        });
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
        if !self.session.chat.active() {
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
        if self.session.chat.active() {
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

    /// Files dropped on the window: on the chat panel they go to the
    /// chat (returns none), anywhere else they are opened as before
    /// (returned). A drag from another program tells the window no
    /// pointer place until the pointer moves again, so with the chat
    /// open the drop waits for it, at most 0.4 s.
    pub(crate) fn route_drop(
        &mut self,
        ctx: &egui::Context,
        dropped: Vec<PathBuf>,
    ) -> Option<Vec<PathBuf>> {
        let now = ctx.input(|i| i.time);
        if !dropped.is_empty() {
            let Some(_) = self.chat_rect else {
                return Some(dropped);
            };
            self.chat_drop = Some((dropped, now));
            ctx.request_repaint();
            return None;
        }
        let (_, at) = self.chat_drop.as_ref()?;
        let waited = now - *at;
        let (pos, moved) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.is_moving()));
        if waited < 0.4 && !(moved && pos.is_some()) {
            ctx.request_repaint();
            return None;
        }
        let (paths, _) = self.chat_drop.take()?;
        let on_chat = self.chat_rect.zip(pos).is_some_and(|(r, p)| r.contains(p));
        if on_chat {
            self.chat_add_paths(paths, true);
            None
        } else {
            Some(paths)
        }
    }

    /// Let the chat's programs read these files and folders, and name
    /// them in the message being written when `attach`. A path inside
    /// the project needs no entry in the list.
    pub(crate) fn chat_add_paths(&mut self, paths: Vec<PathBuf>, attach: bool) {
        let home = self
            .session
            .chat_roots()
            .home
            .map(|h| std::fs::canonicalize(&h).unwrap_or(h));
        for p in paths {
            let p = std::fs::canonicalize(&p).unwrap_or(p);
            if !home.as_ref().is_some_and(|h| p.starts_with(h)) {
                let e = self.call_envelope("chat.allow_read", json!({"path": p}));
                if !e.ok() {
                    if let Some(d) = e.diagnostics.first() {
                        self.set_error(Some(d.clone()));
                    }
                    continue;
                }
            }
            if attach {
                self.chat_state.attach(p);
            }
        }
    }

    /// The programs as the side panel shows them (looked at every few
    /// seconds: finding them reads folders).
    fn chat_look(&mut self, ctx: &egui::Context) {
        const AGAIN: std::time::Duration = std::time::Duration::from_secs(3);
        if self.chat_looked.is_some_and(|t| t.elapsed() < AGAIN) {
            return;
        }
        self.chat_looked = Some(std::time::Instant::now());
        let found = murmel_chat::hub::programs(false);
        let running = murmel_tools::chat::programs_json();
        let runs = |prefix: &str| {
            running["running"]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s["prefix"] == prefix))
        };
        let words = |k: &str| self.chat_words(k);
        self.chat_programs = panel::logos::PROGRAMS
            .iter()
            .map(|(prefix, name, _)| {
                let (state, tone) = if *prefix == "murmel" {
                    (words("chat-program-here"), Tone::Ok)
                } else if runs(prefix) {
                    (words("chat-program-ready"), Tone::Ok)
                } else if found.iter().any(|p| p.prefix == *prefix) {
                    (words("chat-program-found"), Tone::Ok)
                } else {
                    (words("chat-program-missing"), Tone::Off)
                };
                Program {
                    prefix: (*prefix).to_string(),
                    name: (*name).to_string(),
                    state,
                    tone,
                }
            })
            .collect();
        ctx.request_repaint_after(AGAIN);
    }

    pub(crate) fn chat_panel(&mut self, ui: &mut egui::Ui) {
        if self.chat_state.providers.is_empty() {
            self.find_providers();
        }
        let ctx = ui.ctx().clone();
        self.chat_look(&ctx);
        let logos = self
            .chat_logos
            .get_or_insert_with(|| Logos::load(&ctx))
            .clone();
        let p = self.palette(&ctx).clone();
        let mut look = Look::of(
            ui.visuals(),
            Bands {
                ok: color(p.status_ok),
                chats: (color(p.group_model), color(p.group_model_band)),
                files: (color(p.group_results), color(p.group_results_band)),
                programs: (color(p.group_inspect), color(p.group_inspect_band)),
            },
        );
        look.text = color(p.text_primary);
        look.dim = color(p.text_secondary);
        look.accent = color(p.accent);
        look.panel = color(p.bg_panel);
        look.side = color(p.bg_app);
        look.raised = color(p.bg_raised);
        look.line = color(p.line);
        look.row = crate::tree_ui::row_height(self.session.tree.rows);
        let home = self.session.chat_roots().home;
        let programs = self.chat_programs.clone();
        let mut state = std::mem::take(&mut self.chat_state);
        let app = &*self;
        let busy = move |ui: &egui::Ui, rect: egui::Rect, progress: Option<f32>| {
            app.busy_inline(ui, rect, progress);
        };
        let view = View {
            look,
            project: home.as_deref(),
            choose_project: true,
            programs: &programs,
            logos: &logos,
            home: "murmel",
            notices: &[],
            theme_switch: false,
            own: Some(self.chat_own),
            busy: Some(&busy),
        };
        let actions = panel::show(ui, &self.session.chat, &mut state, &view, &|k| {
            self.chat_words(k)
        });
        self.chat_state = state;
        if !self.session.chat.busy() {
            self.focus.offer_id(Region::Chat, panel::input_id());
        }
        for a in actions {
            let (tool, input) = match a {
                Action::Send(text) => ("chat.send", json!({"text": text})),
                Action::Stop => ("chat.stop", json!({})),
                Action::StopJob(id) => ("chat.stop", json!({"job": id})),
                Action::Answer { id, answer } => {
                    ("chat.answer", json!({"call": id, "answer": answer}))
                }
                Action::NewChat => ("chat.new", json!({})),
                Action::Select(id) => ("chat.select", json!({"id": id})),
                Action::Provider(p) => ("settings.set_chat", json!({"provider": p})),
                Action::Model(m) => ("settings.set_chat", json!({"model": m})),
                Action::Pictures(on) => ("settings.set_chat", json!({"pictures": on})),
                Action::Python(true) => match rfd::FileDialog::new().pick_file() {
                    Some(p) => ("settings.set_chat", json!({"python": p})),
                    None => continue,
                },
                Action::Python(false) => ("settings.set_chat", json!({"python": ""})),
                Action::Web(on) => ("settings.set_chat", json!({"web": on})),
                Action::OwnWindow(own) => {
                    self.chat_own_window(own);
                    continue;
                }
                Action::TextSize(t) => ("settings.set_chat", json!({"text_size": t})),
                Action::SetKey(key) => (
                    "chat.set_key",
                    json!({"provider": self.session.chat.provider, "key": key}),
                ),
                Action::ForgetKey => (
                    "chat.forget_key",
                    json!({"provider": self.session.chat.provider}),
                ),
                Action::AddRead { file, attach } => {
                    let mut d = rfd::FileDialog::new();
                    if let Some(h) = self.session.chat_roots().home {
                        d = d.set_directory(h);
                    }
                    let picked = if file {
                        d.pick_files()
                    } else {
                        d.pick_folders()
                    };
                    self.chat_add_paths(picked.unwrap_or_default(), attach);
                    continue;
                }
                Action::ChooseProject => {
                    let mut d = rfd::FileDialog::new();
                    if let Some(h) = self.session.chat_roots().home {
                        d = d.set_directory(h);
                    }
                    match d.pick_folder() {
                        Some(p) => ("chat.set_project", json!({"path": p})),
                        None => continue,
                    }
                }
                // the window's theme is its own setting
                Action::ToggleTheme => continue,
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
