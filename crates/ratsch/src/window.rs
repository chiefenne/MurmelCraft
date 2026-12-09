//! Ratsch's window: the three programs' logos with what each can do now,
//! the project folder, and the chat panel shared with MurmelCraft's window
//! (`murmel_chat::panel`), whose actions are applied here directly.
//!
//! Every program is reached through its own MCP server, started by the
//! hub for the project folder: MurmelCraft's `murmel mcp` (with `--live`
//! while a MurmelCraft window is open, so the assistant drives that
//! window), KoflCraft's `kofl mcp` and FoehnCraft's `foehn mcp`. Each call
//! is judged by the same rules as in MurmelCraft's window and runs on a
//! thread of its own, so the window stays free while a mesh builds.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Align, Layout, RichText, TextureHandle};
use murmel_chat::hub::{self, Hub};
use murmel_chat::panel::{self, Action, PanelState, Provider};
use murmel_chat::providers;
use murmel_chat::{Brain, Conversation, Deferred, Outcome, Roots, Rules, ToolHost, ToolInfo};
use serde_json::Value;

use crate::store::{Chats, Settings, config_dir};
use crate::style;
use crate::words::tr;

/// What the assistant is told about the three programs before your
/// first line.
pub const SYSTEM: &str = "You drive three desktop programs through their tools: MurmelCraft \
(murmel.*, the viewer of meshes and results), KoflCraft (kofl.*, the mesher: it writes meshes \
in meshes/) and FoehnCraft (foehn.*, the solver: it runs cases in runs/). Each tool's id names \
its program, an area and a verb (murmel.view.fit, kofl.mesh.build, foehn.run.start); where tool \
names cannot hold a dot they read murmel__view_fit. Paths are relative to the project folder; \
write new files in exports/, meshes/ or runs/ there. Open a mesh or result in MurmelCraft with \
murmel.mesh.open and call murmel.view.screenshot to see it. Some calls wait for the person's \
approval; a refused call says so in its result: do not try it another way. Answer briefly, in \
the person's language.";

/// How often the programs' state is looked at again (a MurmelCraft
/// window opened or closed, a program installed).
const LOOK_AGAIN: Duration = Duration::from_secs(3);

/// Where Ratsch keeps its files and which project it starts in.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// MurmelCraft's settings folder (none: nothing is kept).
    pub config: Option<PathBuf>,
    /// The project folder to start in (none: the one used last).
    pub project: Option<PathBuf>,
}

/// One program as the top row shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub found: bool,
    /// Its server runs: its number of tools.
    pub tools: Option<usize>,
    /// MurmelCraft's server drives the open window.
    pub live: bool,
}

/// The assistant's calls go to the programs' servers.
struct Host<'a> {
    hub: &'a Mutex<Hub>,
    home: Option<PathBuf>,
    state: PathBuf,
    /// The folders and files beside the project it may read.
    extra: Vec<PathBuf>,
}

impl ToolHost for Host<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        let Some(home) = &self.home else {
            return Vec::new();
        };
        let Ok(mut h) = self.hub.lock() else {
            return Vec::new();
        };
        h.read.clone_from(&self.extra);
        h.ensure(home, &self.state);
        hub::tool_infos(&h.servers)
    }

    fn call_later(&mut self, tool: &str, input: &Value, yours: bool) -> Option<Deferred> {
        let (server, name, cancel) = {
            let h = self.hub.lock().ok()?;
            let (server, name) = h.route(tool)?;
            (server, name, h.cancel.clone())
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let progress = Arc::new(Mutex::new(String::new()));
        let p = progress.clone();
        let input = input.clone();
        std::thread::Builder::new()
            .name("ratsch-call".into())
            .spawn(move || {
                let _ = tx.send(server.call(&name, input, yours, &cancel, p));
            })
            .ok()?;
        Some(Deferred {
            outcome: rx,
            progress,
        })
    }

    fn roots(&self) -> Roots {
        Roots {
            home: self.home.clone(),
            extra: self.extra.clone(),
        }
    }

    fn call(&mut self, tool: &str, _input: Value) -> Outcome {
        // every tool belongs to a program; one that ended is not routed
        let m = format!("no program answers {tool}; it may have ended");
        Outcome {
            ok: false,
            result: serde_json::json!({"error": m}),
            summary: m,
            ..Default::default()
        }
    }
}

pub struct RatschApp {
    pub conv: Conversation,
    pub panel: PanelState,
    pub settings: Settings,
    pub project: Option<PathBuf>,
    /// The folders and files beside the project the programs may read
    /// (the conversation's rules, kept here while a turn has them).
    read: Vec<PathBuf>,
    hub: Mutex<Hub>,
    chats: Chats,
    config: Option<PathBuf>,
    logos: Vec<TextureHandle>,
    pub status: Vec<Status>,
    looked: Option<Instant>,
    /// A problem to show above the chat (a brain that cannot start, a
    /// file that cannot be written).
    pub problem: Option<String>,
    was_busy: bool,
    wake_set: bool,
    /// Tests: the brain every line goes to instead of the provider's.
    #[allow(clippy::type_complexity)]
    pub test_brain: Option<Box<dyn FnMut() -> Box<dyn Brain>>>,
}

impl RatschApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: Options) -> Self {
        let mut problem = None;
        let (settings, chats) = match &opts.config {
            Some(dir) => {
                let (s, p1) = Settings::read(dir);
                let (c, p2) = Chats::read(dir);
                problem = p1.or(p2);
                (s, c)
            }
            None => (Settings::default(), Chats::default()),
        };
        match style::Tokens::builtin() {
            Ok(t) => style::install(&cc.egui_ctx, &t),
            Err(e) => problem = Some(e),
        }
        cc.egui_ctx.set_theme(if settings.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        let mut conv = Conversation::default();
        conv.provider.clone_from(&settings.provider);
        conv.models.clone_from(&settings.models);
        conv.local_url.clone_from(&settings.local_url);
        conv.pictures = settings.pictures;
        conv.cost_cap_usd = settings.cost_cap_usd;
        conv.background = true;
        conv.system = SYSTEM.into();
        let project = opts
            .project
            .or_else(|| settings.project.clone())
            .map(|p| std::path::absolute(&p).unwrap_or(p));
        let mut hub = Hub::default();
        hub.murmel = true;
        let mut app = Self {
            conv,
            panel: PanelState::default(),
            settings,
            project: None,
            read: Vec::new(),
            hub: Mutex::new(hub),
            chats,
            config: opts.config,
            logos: crate::logos::load(&cc.egui_ctx).unwrap_or_default(),
            status: vec![Status::default(); crate::logos::PROGRAMS.len()],
            looked: None,
            problem,
            was_busy: false,
            wake_set: false,
            test_brain: None,
        };
        if let Some(p) = project {
            app.set_project(p);
        }
        app.find_providers();
        app.panel.focus_input = true;
        app
    }

    /// Where the programs keep their own files (FoehnCraft's action
    /// table), shared with MurmelCraft's window.
    fn hub_state(&self) -> PathBuf {
        self.config
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("murmelcraft"))
            .join("programs")
    }

    /// Work in the project folder `p`: its chats come back, the programs
    /// start there with the next line.
    pub fn set_project(&mut self, p: PathBuf) {
        if self.project.as_ref() == Some(&p) {
            return;
        }
        if self.conv.busy() {
            self.problem = Some("stop the answer before choosing another folder".into());
            return;
        }
        self.keep_chats();
        self.conv.restore(self.chats.of(&p));
        self.conv.rules = Rules::read(&p).unwrap_or_else(|e| {
            self.problem = Some(e);
            Rules::default()
        });
        self.settings.project = Some(p.clone());
        self.project = Some(p);
        self.read = self.conv.rules.read_paths();
        self.save_settings();
        self.looked = None;
    }

    /// Let the programs read `path` too, or no longer; kept in the
    /// project's murmel-agents.toml.
    fn change_read(&mut self, path: &std::path::Path, add: bool) {
        let Some(home) = self.project.clone() else {
            self.problem = Some(tr("ratsch-project-none"));
            return;
        };
        let r = if add {
            self.conv.rules.allow_read(path).map(|_| ())
        } else {
            self.conv.rules.forget_read(path);
            Ok(())
        };
        match r.and_then(|()| self.conv.rules.write(&home)) {
            Ok(()) => self.problem = None,
            Err(e) => self.problem = Some(e),
        }
        self.read = self.conv.rules.read_paths();
        self.looked = None;
    }

    /// The assistants and why one cannot be used now.
    fn find_providers(&mut self) {
        self.panel.providers = providers::ASSISTANTS
            .iter()
            .map(|(id, label)| Provider {
                id: (*id).to_string(),
                label: (*label).to_string(),
                missing: providers::choice_problem(id),
                key: providers::key_shown(id),
            })
            .collect();
        self.panel.models = providers::model_names(&self.conv.provider, &self.conv.local_url);
    }

    fn save_settings(&mut self) {
        if let Some(dir) = &self.config
            && let Err(e) = self.settings.write(dir)
        {
            self.problem = Some(e);
        }
    }

    /// Keep the chats of the project shown in the chats file.
    fn keep_chats(&mut self) {
        let Some(p) = self.project.clone() else {
            return;
        };
        self.chats.keep(&p, &self.conv.chats);
        if let Some(dir) = &self.config
            && let Err(e) = self.chats.write(dir)
        {
            self.problem = Some(e);
        }
    }

    fn host(&self) -> Host<'_> {
        Host {
            hub: &self.hub,
            home: self.project.clone(),
            state: self.hub_state(),
            extra: self.read.clone(),
        }
    }

    /// Send `text` to the assistant chosen.
    fn send(&mut self, text: &str) {
        let provider = self.conv.provider.clone();
        let brain = match self.conv.take_brain(&provider) {
            Some(b) => b,
            None => match self.test_brain.as_mut() {
                Some(f) => f(),
                None => match providers::brain(&provider, &self.conv) {
                    Ok(b) => b,
                    Err((code, m)) => {
                        self.problem = Some(format!("{code}: {m}"));
                        return;
                    }
                },
            },
        };
        // a new chat reads the rules beside the project
        if self.conv.chat().is_none_or(|c| c.entries.is_empty())
            && let Some(p) = &self.project
        {
            match Rules::read(p) {
                Ok(r) => self.conv.rules = r,
                Err(e) => self.problem = Some(e),
            }
            self.read = self.conv.rules.read_paths();
        }
        self.problem = None;
        let mut conv = std::mem::take(&mut self.conv);
        let r = conv.send(text, &provider, brain, &mut self.host());
        self.conv = conv;
        match r {
            // the chats are kept when this answer ends, even when it
            // ends before the next frame looks
            Ok(()) => self.was_busy = true,
            Err(e) => self.problem = Some(e),
        }
    }

    fn apply(&mut self, a: Action) {
        match a {
            Action::Send(text) => self.send(&text),
            Action::Stop => {
                if let Ok(mut h) = self.hub.lock() {
                    h.stop();
                }
                self.conv.stop();
            }
            Action::Answer { id, answer } => {
                let mut conv = std::mem::take(&mut self.conv);
                let r = conv.answer(&id, answer, &mut self.host());
                self.conv = conv;
                self.was_busy = true;
                if let Err(e) = r {
                    self.problem = Some(e);
                }
            }
            Action::NewChat => {
                self.conv.new_chat();
                self.panel.focus_input = true;
            }
            Action::Select(id) => {
                if let Err(e) = self.conv.select(id) {
                    self.problem = Some(e);
                }
            }
            Action::Provider(p) => {
                self.conv.provider.clone_from(&p);
                self.settings.provider = p;
                self.panel.models =
                    providers::model_names(&self.conv.provider, &self.conv.local_url);
                self.save_settings();
            }
            Action::Model(m) => {
                let p = self.conv.provider.clone();
                if m.is_empty() {
                    self.conv.models.remove(&p);
                } else {
                    self.conv.models.insert(p, m);
                }
                self.settings.models = self.conv.models.clone();
                self.save_settings();
            }
            Action::Pictures(on) => {
                self.conv.pictures = on;
                self.settings.pictures = on;
                self.save_settings();
            }
            Action::SetKey(key) => {
                match murmel_chat::keys::set(&self.conv.provider, key.trim()) {
                    Ok(()) => self.problem = None,
                    Err(e) => self.problem = Some(e),
                }
                self.find_providers();
            }
            Action::AddRead { file } => {
                let mut d = rfd::FileDialog::new();
                if let Some(p) = &self.project {
                    d = d.set_directory(p);
                }
                let picked = if file { d.pick_file() } else { d.pick_folder() };
                if let Some(p) = picked {
                    self.change_read(&p, true);
                }
            }
            Action::RemoveRead(p) => self.change_read(std::path::Path::new(&p), false),
            Action::ForgetKey => {
                if let Err(e) = murmel_chat::keys::forget(&self.conv.provider) {
                    self.problem = Some(e);
                }
                self.find_providers();
            }
        }
    }

    /// Take what the assistant sent and run its calls; keep the chats
    /// once an answer ends.
    fn pump(&mut self, ctx: &egui::Context) {
        if !self.wake_set {
            let c = ctx.clone();
            self.conv.set_wake(Arc::new(move || c.request_repaint()));
            self.wake_set = true;
        }
        if self.conv.busy() {
            let mut conv = std::mem::take(&mut self.conv);
            conv.pump(&mut self.host());
            self.conv = conv;
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let busy = self.conv.busy();
        if self.was_busy && !busy {
            self.keep_chats();
            self.looked = None;
        }
        self.was_busy = busy;
    }

    /// What each program can do now (looked at every few seconds).
    fn look(&mut self, ctx: &egui::Context) {
        if self.looked.is_some_and(|t| t.elapsed() < LOOK_AGAIN) {
            return;
        }
        self.looked = Some(Instant::now());
        let found = hub::programs(true);
        let Ok(h) = self.hub.lock() else { return };
        self.status = crate::logos::PROGRAMS
            .iter()
            .map(|(prefix, _, _)| {
                let server = h.servers.iter().find(|s| s.prefix == *prefix && s.alive());
                Status {
                    found: found.iter().any(|p| p.prefix == *prefix),
                    tools: server.map(|s| s.tools.len()),
                    live: server.is_some_and(|s| s.live),
                }
            })
            .collect();
        ctx.request_repaint_after(LOOK_AGAIN);
    }

    fn status_text(&self, i: usize) -> String {
        let s = self.status.get(i).cloned().unwrap_or_default();
        if !s.found && s.tools.is_none() {
            return tr("ratsch-missing");
        }
        let what = match (i, s.tools) {
            (0, Some(_)) if s.live => tr("ratsch-window"),
            (0, Some(_)) => tr("ratsch-headless"),
            _ => tr("ratsch-ready"),
        };
        match s.tools {
            Some(n) => format!("{what} · {n} {}", tr("ratsch-tools")),
            None => what,
        }
    }

    fn programs_row(&mut self, ui: &mut egui::Ui) {
        // a narrow window puts a program on the next line instead of
        // squeezing its words
        ui.horizontal_wrapped(|ui| {
            for (i, (_, name, _)) in crate::logos::PROGRAMS.iter().enumerate() {
                // a logo and its words stay together
                ui.horizontal(|ui| {
                    if let Some(t) = self.logos.get(i) {
                        ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(36.0, 36.0)));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.label(RichText::new(*name).strong());
                        let found = self
                            .status
                            .get(i)
                            .is_some_and(|s| s.found || s.tools.is_some());
                        let text = RichText::new(self.status_text(i)).small();
                        let text = if found {
                            text.weak()
                        } else {
                            text.color(ui.visuals().warn_fg_color)
                        };
                        ui.label(text).on_hover_text(tr("ratsch-programs-tip"));
                    });
                });
                ui.add_space(12.0);
            }
        });
    }

    /// Light or dark, at the right end of the project row.
    fn theme_button(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let dark = ui.visuals().dark_mode;
            let glyph = if dark {
                style::icon::SUN
            } else {
                style::icon::MOON
            };
            let name = tr("ratsch-theme");
            let r = ui.button(glyph).on_hover_text(name.clone());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &name));
            if r.clicked() {
                ui.ctx().set_theme(if dark {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                });
                self.settings.dark = !dark;
                self.save_settings();
            }
        });
    }

    fn project_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("ratsch-project")).weak());
            match &self.project {
                Some(p) => ui.label(RichText::new(p.display().to_string()).monospace()),
                None => ui.label(RichText::new(tr("ratsch-project-none")).italics()),
            };
            if ui
                .button(tr("ratsch-project-choose"))
                .on_hover_text(tr("ratsch-project-choose-tip"))
                .clicked()
            {
                let mut d = rfd::FileDialog::new();
                if let Some(p) = &self.project {
                    d = d.set_directory(p);
                }
                if let Some(p) = d.pick_folder() {
                    self.set_project(p);
                }
            }
            self.theme_button(ui);
        });
        let problems = self
            .hub
            .lock()
            .map(|h| h.problems.clone())
            .unwrap_or_default();
        for p in self.problem.iter().chain(problems.iter()) {
            ui.label(RichText::new(p).color(ui.visuals().warn_fg_color));
        }
    }

    /// The window's content, also for tests.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        self.look(&ctx);
        let fill = ui.visuals().panel_fill;
        egui::Panel::top("ratsch-top")
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                self.programs_row(ui);
                ui.add_space(4.0);
                self.project_row(ui);
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                let mut state = std::mem::take(&mut self.panel);
                let actions = panel::show(ui, &self.conv, &mut state, &|k| tr(k));
                self.panel = state;
                for a in actions {
                    self.apply(a);
                }
            });
    }
}

impl eframe::App for RatschApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        RatschApp::ui(self, ui);
    }
}

/// Opens the window.
pub fn run(project: Option<PathBuf>) -> Result<(), String> {
    let mut viewport = egui::ViewportBuilder::default();
    if let Some(i) = crate::logos::icon() {
        viewport = viewport.with_icon(i);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title("Ratsch")
            .with_inner_size([560.0, 760.0])
            .with_min_inner_size([420.0, 480.0]),
        ..Default::default()
    };
    let opts = Options {
        config: config_dir(),
        project,
    };
    eframe::run_native(
        "Ratsch",
        options,
        Box::new(move |cc| Ok(Box::new(RatschApp::new(cc, opts)))),
    )
    .map_err(|e| e.to_string())
}
