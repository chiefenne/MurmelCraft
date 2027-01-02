//! Search (S or Ctrl + K; the maintainer's cards of 2026-12-01): one
//! field that finds every command, the items of the model tree, the
//! saved views, the sections of Settings and the help pages, with typos
//! forgiven and what was chosen lately first; that runs a typed command
//! with its values (`slice z 0.3`, read by `murmel_tools::phrase`); and
//! that opens a form of a tool's fields on Tab. Each choice ends in a
//! registered tool, as a key or a menu would.

use std::collections::BTreeMap;

use egui::{Key, Modifiers, RichText, Role, WidgetInfo};
use murmel_engine::Item;
use murmel_tools::commands::Command;
use murmel_tools::phrase::{self, Problem, Typed};
use serde_json::{Map, Value, json};

use crate::app::MurmelApp;
use crate::commands::key_text;
use crate::style::color;

/// The rows shown at most.
const MAX_ROWS: usize = 60;
/// The lately chosen rows shown while nothing is typed.
const RECENT_ROWS: usize = 8;

/// The sections of Settings the search finds, by their heading's key.
pub(crate) const SETTINGS: &[&str] = &[
    "settings-theme",
    "settings-units",
    "settings-tree",
    "settings-busy",
    "settings-navigation",
    "settings-view-cube",
    "settings-agents",
    "settings-help",
    "settings-colors",
    "settings-defaults",
    "settings-memory",
];

/// The search's state while it is open.
#[derive(Default)]
pub struct Palette {
    pub query: String,
    pub selected: usize,
    pub focus: bool,
    /// Frames in which the letter typed to open the search (S) is kept
    /// out of the field.
    pub swallow: u8,
    /// The item whose actions are listed (Enter on a patch, a zone).
    pub item: Option<(String, String)>,
    /// The form of a tool's fields (Tab).
    pub form: Option<Form>,
    /// The typed line arrow up brought back, by its place in the history.
    pub recall: Option<usize>,
    /// Why the last choice did not run.
    pub note: Option<String>,
}

/// The form of a tool's fields: each field's text (or choice) as typed.
pub struct Form {
    pub tool: &'static str,
    pub title: String,
    pub fields: Vec<(String, Value)>,
    pub required: Vec<String>,
    pub texts: BTreeMap<String, String>,
    pub focus: bool,
}

/// What a row does.
#[derive(Clone)]
enum Target {
    Command(Command),
    Typed(Typed),
    /// A patch, a zone, a result: Enter lists its actions.
    Item {
        id: String,
        label: String,
        mesh: bool,
    },
    /// One action of the item listed.
    Call(&'static str, Value),
    View(String),
    Setting(&'static str),
    Help(&'static str),
    Egg(crate::burrow::Egg),
}

/// One row of the list.
#[derive(Clone)]
struct Row {
    /// Its id in the history (`slice.set:x`, `item:patch:outlet`).
    key: String,
    target: Target,
    label: String,
    /// Its kind (the group, "Patch", "Help") and its tip line.
    kind: String,
    line: String,
    keys: String,
    /// Whether it applies now (a command needing a selection does not
    /// while nothing is selected).
    enabled: bool,
    score: f32,
}

/// A field's value as the form's text shows it.
fn text_of(v: &Value) -> String {
    match v {
        Value::Null => "none".into(),
        Value::Bool(b) => if *b { "on" } else { "off" }.into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(text_of).collect::<Vec<_>>().join(", "),
        Value::Object(_) => v.to_string(),
    }
}

/// `~/` at the start of a typed path is the home folder.
fn expand(path: &str) -> std::path::PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => std::path::PathBuf::from(home).join(rest),
        _ => std::path::PathBuf::from(path),
    }
}

impl MurmelApp {
    /// A heading of Settings; the one the search chose scrolls into view.
    pub(crate) fn settings_heading(&mut self, ui: &mut egui::Ui, key: &'static str) {
        let r = ui.heading(self.i18n.tr(key));
        if self.settings_jump == Some(key) {
            r.scroll_to_me(Some(egui::Align::TOP));
            self.settings_jump = None;
        }
    }

    pub(crate) fn open_palette(&mut self, query: String) {
        if !self.search_history_read {
            self.search_history_read = true;
            if let Some(dir) = &self.session.config_dir {
                self.search_history = murmel_engine::search_history::load(dir);
            }
        }
        self.palette = Some(Palette {
            query,
            focus: true,
            ..Default::default()
        });
    }

    /// Note a choice (and the line typed for it) in the history, and
    /// write the history when there is a settings folder.
    fn remember(&mut self, key: &str, line: Option<&str>) {
        self.search_history.add_used(key);
        if let Some(l) = line {
            self.search_history.add_line(l);
        }
        if let Some(dir) = &self.session.config_dir
            && self.session.remember_recent
        {
            let _ = murmel_engine::search_history::save(dir, &self.search_history);
        }
    }

    /// A tool's name as the search shows it.
    fn tool_name(&self, tool: &str) -> String {
        murmel_tools::find(tool)
            .map(|t| self.i18n.tr(t.label_key))
            .unwrap_or_else(|| tool.to_string())
    }

    /// The one-line tip of the help page about `id`, if any.
    fn tip_line(&self, id: &str) -> String {
        murmel_engine::help::page_for(id)
            .map(|p| self.i18n.tr(&p.line_key()))
            .unwrap_or_default()
    }

    /// The items of the open mesh the search finds: zones, cell types,
    /// patches, saved views, measurements, probes and results drawn.
    fn item_rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        let mesh = self.session.mesh_or_empty();
        for (group, rows) in self.rows() {
            let kind = self.i18n.tr(group);
            for r in rows {
                let id = r.item.id(mesh);
                out.push(Row {
                    key: format!("item:{id}"),
                    target: Target::Item {
                        id: id.clone(),
                        label: r.label.clone(),
                        mesh: true,
                    },
                    label: r.label,
                    kind: kind.clone(),
                    line: id,
                    keys: String::new(),
                    enabled: true,
                    score: 0.0,
                });
            }
        }
        let d = &self.session.display;
        let view = self.i18n.tr("search-kind-view");
        for v in &d.views {
            out.push(Row {
                key: format!("view:{}", v.name),
                target: Target::View(v.name.clone()),
                label: v.name.clone(),
                kind: view.clone(),
                line: String::new(),
                keys: String::new(),
                enabled: true,
                score: 0.0,
            });
        }
        let mut others: Vec<(Item, String)> = Vec::new();
        others.extend(
            d.measurements
                .iter()
                .map(|x| Item::Measure(x.n))
                .chain(d.probes.iter().map(|x| Item::Probe(x.n)))
                .map(|i| (i, self.measure_name(i))),
        );
        for i in d.results_drawn() {
            let label = match i {
                Item::Slice(k) => self.slice_label(k as usize),
                Item::Iso(k) => self.iso_label(k as usize),
                Item::Surface(k) => self.surface_label(k as usize),
                Item::Datum(k) => self.datum_label(k as usize),
                Item::Liquid => self.i18n.tr("tree-liquid"),
                Item::Gas => self.i18n.tr("tree-gas"),
                Item::Stream(k) => self.stream_label(k as usize),
                Item::Region(k) => self.region_label(k as usize),
                Item::Arrows => self.arrows_label(),
                _ => continue,
            };
            others.push((i, label));
        }
        let kind = self.i18n.tr("search-kind-item");
        for (i, label) in others {
            let id = i.id(mesh);
            out.push(Row {
                key: format!("item:{id}"),
                target: Target::Item {
                    id: id.clone(),
                    label: label.clone(),
                    mesh: false,
                },
                label,
                kind: kind.clone(),
                line: id,
                keys: String::new(),
                enabled: true,
                score: 0.0,
            });
        }
        out
    }

    /// Every row the search can show, unscored.
    fn all_rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        for c in &self.commands {
            let enabled = self.applies(c).is_ok();
            out.push(Row {
                key: c.id.clone(),
                target: Target::Command(c.clone()),
                label: self.i18n.tr(&c.label_key),
                kind: self.i18n.tr(&format!("group-{}", c.group)),
                line: self.tip_line(&c.id),
                keys: c
                    .keys
                    .iter()
                    .filter(|k| !murmel_engine::keys::is_spacemouse(k))
                    .map(|k| key_text(k))
                    .collect::<Vec<_>>()
                    .join(", "),
                enabled,
                score: 0.0,
            });
        }
        out.extend(self.item_rows());
        let settings = self.i18n.tr("settings-title");
        for s in SETTINGS {
            out.push(Row {
                key: format!("setting:{s}"),
                target: Target::Setting(s),
                label: self.i18n.tr(s),
                kind: settings.clone(),
                line: String::new(),
                keys: String::new(),
                enabled: true,
                score: 0.0,
            });
        }
        let help = self.i18n.tr("search-kind-help");
        for p in murmel_engine::help::pages() {
            out.push(Row {
                key: format!("help:{}", p.name),
                target: Target::Help(p.name),
                label: self.i18n.tr(&p.title_key()),
                kind: help.clone(),
                line: self.i18n.tr(&p.line_key()),
                keys: String::new(),
                enabled: true,
                score: 0.0,
            });
        }
        out
    }

    /// The actions of an item: select it, fit the view to it, and for
    /// the parts of the mesh hide or show it and show it alone.
    fn item_actions(&self, id: &str, label: &str, mesh: bool) -> Vec<Row> {
        let hidden = Item::parse(id, self.session.mesh_or_empty())
            .is_some_and(|i| self.session.display.is_hidden(i));
        let mut v: Vec<(&str, &'static str, Value)> =
            vec![("search-item-select", "select.item", json!({ "item": id }))];
        if mesh {
            v.push(("search-item-fit", "view.fit", json!({ "item": id })));
            if hidden {
                v.push((
                    "search-item-show",
                    "display.visibility",
                    json!({"action": "show", "items": [id]}),
                ));
            } else {
                v.push((
                    "search-item-hide",
                    "display.visibility",
                    json!({"action": "hide", "items": [id]}),
                ));
            }
            v.push((
                "search-item-isolate",
                "display.visibility",
                json!({"action": "isolate", "items": [id]}),
            ));
        }
        v.into_iter()
            .map(|(key, tool, input)| Row {
                key: format!("item:{id}"),
                label: self
                    .i18n
                    .tr_args(key, &[("item", label.to_string().into())]),
                kind: self.tool_name(tool),
                line: String::new(),
                keys: String::new(),
                enabled: true,
                score: 0.0,
                target: Target::Call(tool, input),
            })
            .collect()
    }

    /// The row of a typed command, or why the words after a known verb
    /// fit no field.
    fn typed_row(&self, query: &str) -> (Option<Row>, Option<String>) {
        let words = phrase::split(query);
        match phrase::parse(query, Some(&self.session)) {
            Ok(t) => {
                let named = t.head.split_whitespace().count();
                if words.len() <= named && !t.head.contains('.') {
                    return (None, None);
                }
                let input = t
                    .input
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .map(|(k, v)| format!("{k} {}", text_of(v)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let line = if t.missing.is_empty() {
                    input
                } else {
                    self.i18n.tr_args(
                        "search-typed-missing",
                        &[("fields", t.missing.join(", ").into())],
                    )
                };
                let row = Row {
                    key: t.tool.to_string(),
                    label: self.i18n.tr_args(
                        "search-typed-run",
                        &[("tool", self.tool_name(t.tool).into())],
                    ),
                    kind: t.tool.to_string(),
                    line,
                    keys: if t.missing.is_empty() {
                        "Enter".into()
                    } else {
                        "Tab".into()
                    },
                    enabled: true,
                    score: f32::MAX,
                    target: Target::Typed(t),
                };
                (Some(row), None)
            }
            Err(Problem::NoTool) => (None, None),
            Err(Problem::Word(w)) => (
                None,
                Some(
                    self.i18n
                        .tr_args("search-typed-word", &[("word", w.into())]),
                ),
            ),
            Err(Problem::Field(f)) => (
                None,
                Some(
                    self.i18n
                        .tr_args("search-typed-field", &[("field", f.into())]),
                ),
            ),
            Err(Problem::Value { field, word }) => (
                None,
                Some(self.i18n.tr_args(
                    "search-typed-value",
                    &[("field", field.into()), ("word", word.into())],
                )),
            ),
        }
    }

    /// The rows for `query`, best first, and a note on a typed command
    /// that cannot be read.
    fn palette_rows(&self, pal: &Palette) -> (Vec<Row>, Option<String>) {
        if let Some((id, label)) = &pal.item {
            let mesh = id.contains(':')
                && ["zone:", "kind:", "patch:"]
                    .iter()
                    .any(|p| id.starts_with(p));
            let rows = self
                .item_actions(id, label, mesh)
                .into_iter()
                .filter(|r| murmel_tools::search::score(&pal.query, &[(&r.label, 1.0)]).is_some())
                .collect();
            return (rows, None);
        }
        let all = self.all_rows();
        let q = pal.query.trim();
        if q.is_empty() {
            // Lately chosen first, then every command in the sheet's
            // order, those that apply now first.
            let mut out: Vec<Row> = Vec::new();
            for key in &self.search_history.used {
                if out.len() == RECENT_ROWS {
                    break;
                }
                if let Some(r) = all.iter().find(|r| &r.key == key && r.enabled) {
                    out.push(r.clone());
                }
            }
            let mut rest: Vec<Row> = all
                .into_iter()
                .filter(|r| matches!(r.target, Target::Command(_)))
                .filter(|r| !out.iter().any(|o| o.key == r.key))
                .collect();
            rest.sort_by_key(|r| !r.enabled);
            out.extend(rest);
            out.truncate(MAX_ROWS);
            return (out, None);
        }
        if let Some(egg) = crate::burrow::Egg::of(q) {
            let row = Row {
                key: String::new(),
                target: Target::Egg(egg),
                label: self.i18n.tr("burrow-word"),
                kind: self.i18n.tr("burrow-word-line"),
                line: String::new(),
                keys: "Enter".into(),
                enabled: true,
                score: f32::MAX,
            };
            return (vec![row], None);
        }
        let (typed, note) = self.typed_row(q);
        let mut scored: Vec<Row> = all
            .into_iter()
            .filter_map(|mut r| {
                let s = murmel_tools::search::score(
                    q,
                    &[
                        (&r.label, 1.0),
                        (&r.kind, 0.6),
                        (&r.key, 0.5),
                        (&r.line, 0.35),
                    ],
                )?;
                let s = s + 0.15 * self.search_history.recency(&r.key);
                r.score = if r.enabled { s } else { s * 0.8 };
                Some(r)
            })
            .collect();
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        scored.truncate(MAX_ROWS);
        let mut out: Vec<Row> = typed.into_iter().collect();
        out.extend(scored);
        (out, note)
    }

    /// The fields of `tool` with the values to start from: its last
    /// input, the command's own input, then what was typed.
    fn form_for(&self, tool: &'static str, start: &Value) -> Option<Form> {
        let t = murmel_tools::find(tool)?;
        let schema = t.input_schema();
        let props = schema["properties"].as_object()?;
        if props.is_empty() {
            return None;
        }
        let required: Vec<String> = schema["required"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        // Required fields first, then the verb's own order, then the rest.
        let order: Vec<String> = phrase::VERBS
            .iter()
            .find(|v| v.tool == tool)
            .map(|v| {
                v.order
                    .iter()
                    .map(|o| o.trim_end_matches("...").to_string())
                    .collect()
            })
            .unwrap_or_default();
        let mut names: Vec<String> = required.clone();
        names.extend(order.into_iter().filter(|o| !required.contains(o)));
        names.extend(props.keys().filter(|k| !required.contains(k)).cloned());
        names.dedup();
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        let mut values: Map<String, Value> = self
            .last_inputs
            .get(tool)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        if let Some(o) = start.as_object() {
            values.extend(o.clone());
        }
        let texts = names
            .iter()
            .filter_map(|n| values.get(n).map(|v| (n.clone(), text_of(v))))
            .collect();
        Some(Form {
            tool,
            title: self.tool_name(tool),
            fields: names
                .into_iter()
                .filter_map(|n| props.get(&n).map(|s| (n, s.clone())))
                .collect(),
            required,
            texts,
            focus: true,
        })
    }

    /// The input a form's texts make, or what is wrong with them.
    fn form_input(&self, f: &Form) -> Result<Value, String> {
        let mut input = Map::new();
        for (name, schema) in &f.fields {
            let text = f.texts.get(name).map(|t| t.trim()).unwrap_or("");
            if text.is_empty() {
                if f.required.contains(name) {
                    return Err(self
                        .i18n
                        .tr_args("search-form-needs", &[("field", name.clone().into())]));
                }
                continue;
            }
            let v = if schema["type"] == "object"
                || schema["oneOf"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x["type"] == "object"))
            {
                serde_json::from_str::<Value>(text).ok()
            } else {
                phrase::value_of(schema, text)
            };
            match v {
                Some(v) => {
                    let v = if matches!(name.as_str(), "item" | "items") {
                        phrase::items(Some(&self.session), v)
                    } else {
                        v
                    };
                    input.insert(name.clone(), v);
                }
                None => {
                    return Err(self.i18n.tr_args(
                        "search-typed-value",
                        &[
                            ("field", name.clone().into()),
                            ("word", text.to_string().into()),
                        ],
                    ));
                }
            }
        }
        Ok(Value::Object(input))
    }

    /// Run a tool with an input chosen in the search: a file to open goes
    /// the window's way (read in the background), anything else is a
    /// call.
    fn run_input(&mut self, tool: &'static str, input: Value) {
        self.last_inputs.insert(tool.to_string(), input.clone());
        if matches!(tool, "mesh.open" | "session.load")
            && let Some(p) = input["path"].as_str()
        {
            let path = expand(p);
            match input["mode"].as_str() {
                Some("whole") => self.open_path_as(path, murmel_engine::OpenMode::Whole),
                Some("overview") => self.open_path_as(path, murmel_engine::OpenMode::Overview),
                _ => self.open_path(path),
            }
            return;
        }
        let mut input = input;
        for k in ["path", "out", "output", "file"] {
            if let Some(p) = input[k].as_str() {
                input[k] = json!(expand(p));
            }
        }
        self.call(tool, input);
    }

    /// Do what a row says; `false` keeps the search open (an item's
    /// actions, a form).
    fn choose(&mut self, ctx: &egui::Context, pal: &mut Palette, row: Row) -> bool {
        if !row.enabled {
            pal.note = Some(self.i18n.tr("search-not-now"));
            return false;
        }
        match row.target {
            Target::Command(c) => {
                self.remember(&row.key, None);
                self.run_command(ctx, &c);
            }
            Target::Typed(t) => {
                if !t.missing.is_empty() {
                    pal.form = self.form_for(t.tool, &t.input);
                    return pal.form.is_none();
                }
                let line = pal.query.trim().to_string();
                self.remember(t.tool, Some(&line));
                self.run_input(t.tool, t.input);
            }
            Target::Item { id, label, mesh } => {
                if !mesh {
                    self.remember(&row.key, None);
                    self.call("select.item", json!({ "item": id }));
                    return true;
                }
                pal.item = Some((id, label));
                pal.query.clear();
                pal.selected = 0;
                pal.focus = true;
                return false;
            }
            Target::Call(tool, input) => {
                self.remember(&row.key, None);
                self.call(tool, input);
            }
            Target::View(name) => {
                self.remember(&row.key, None);
                self.call("views.go", json!({ "name": name }));
            }
            Target::Setting(key) => {
                self.remember(&row.key, None);
                self.settings_open = true;
                self.settings_jump = Some(key);
            }
            Target::Help(page) => {
                self.remember(&row.key, None);
                self.open_help(Some(page));
            }
            // not remembered: the history would give the word away
            Target::Egg(egg) => self.open_egg(ctx, egg),
        }
        true
    }

    /// Tab on a row: the form of its tool, with the row's input.
    fn form_of_row(&self, row: &Row) -> Option<Form> {
        match &row.target {
            Target::Command(c) => {
                let tool = c.tool()?;
                let start = c.input(&self.session).map(|(_, v)| v).unwrap_or(json!({}));
                self.form_for(tool, &start)
            }
            Target::Typed(t) => self.form_for(t.tool, &t.input),
            Target::Call(tool, input) => self.form_for(tool, input),
            _ => None,
        }
    }

    /// The help page of a row (F1).
    fn page_of_row(row: &Row) -> Option<&'static str> {
        match &row.target {
            Target::Command(c) => murmel_engine::help::page_for(&c.id)
                .or_else(|| c.tool().and_then(murmel_engine::help::page_for))
                .map(|p| p.name),
            Target::Typed(t) => murmel_engine::help::page_for(t.tool).map(|p| p.name),
            Target::Help(p) => Some(p),
            Target::Egg(_) => None,
            Target::Item { .. } | Target::Call(..) | Target::View(_) => {
                murmel_engine::help::page("panels").map(|p| p.name)
            }
            Target::Setting(_) => murmel_engine::help::page_for("window.settings").map(|p| p.name),
        }
    }

    /// The search: type to find, arrows to choose, Enter to run, Tab for
    /// the form, F1 for the help page, arrow up for a line typed before,
    /// Esc to go back or close.
    pub(crate) fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut pal) = self.palette.take() else {
            return;
        };
        // The S that opened the search is no text of it.
        if pal.swallow > 0 {
            pal.swallow -= 1;
            ctx.input_mut(|i| {
                let mut dropped = false;
                i.events.retain(|e| {
                    let s = matches!(e, egui::Event::Text(t) if t.eq_ignore_ascii_case("s"));
                    if s && !dropped {
                        dropped = true;
                        return false;
                    }
                    true
                });
                if dropped {
                    pal.swallow = 0;
                }
            });
        }
        let open = if pal.form.is_some() {
            self.form_window(ctx, &mut pal)
        } else {
            self.list_window(ctx, &mut pal)
        };
        if open && self.palette.is_none() {
            self.palette = Some(pal);
        }
    }

    /// The list of rows; `false` when the search closes.
    fn list_window(&mut self, ctx: &egui::Context, pal: &mut Palette) -> bool {
        let p = self.palette(ctx).clone();
        let (rows, typed_note) = self.palette_rows(pal);
        let (up, down, enter, esc, tab, f1, backspace) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::Tab),
                i.consume_key(Modifiers::NONE, Key::F1),
                pal.query.is_empty() && i.key_pressed(Key::Backspace),
            )
        });
        // Arrow up on an empty field (or through lines brought back)
        // brings back the lines typed before.
        let lines = &self.search_history.lines;
        let recalling = pal.item.is_none() && (pal.query.is_empty() || pal.recall.is_some());
        let mut moved = false;
        if up && recalling && !lines.is_empty() && (pal.recall.is_some() || pal.selected == 0) {
            let k = pal.recall.map_or(0, |k| (k + 1).min(lines.len() - 1));
            pal.recall = Some(k);
            pal.query = lines[k].clone();
            pal.selected = 0;
            pal.focus = true;
        } else if down && pal.recall.is_some() {
            match pal.recall {
                Some(0) | None => {
                    pal.recall = None;
                    pal.query.clear();
                }
                Some(k) => {
                    pal.recall = Some(k - 1);
                    pal.query = lines[k - 1].clone();
                }
            }
            pal.focus = true;
        } else {
            if down {
                pal.selected = (pal.selected + 1).min(rows.len().saturating_sub(1));
                moved = true;
            }
            if up {
                pal.selected = pal.selected.saturating_sub(1);
                moved = true;
            }
        }
        pal.selected = pal.selected.min(rows.len().saturating_sub(1));
        if esc || (backspace && pal.item.is_some()) {
            if pal.item.is_some() {
                pal.item = None;
                pal.query.clear();
                pal.selected = 0;
                pal.focus = true;
                return true;
            }
            return !esc;
        }
        if f1 && let Some(page) = rows.get(pal.selected).and_then(Self::page_of_row) {
            self.open_help(Some(page));
            return false;
        }
        if tab {
            match rows.get(pal.selected).and_then(|r| self.form_of_row(r)) {
                Some(f) => {
                    pal.form = Some(f);
                    return true;
                }
                None => pal.note = Some(self.i18n.tr("search-no-form")),
            }
        }
        let mut chosen: Option<Row> = None;
        if enter {
            chosen = rows.get(pal.selected).cloned();
        }
        let screen = ctx.content_rect();
        let width = 600.0f32.min(screen.width() - 32.0);
        egui::Area::new(egui::Id::unique("command-palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                screen.center().x - width / 2.0,
                screen.top() + 72.0,
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    if let Some((_, label)) = &pal.item {
                        ui.label(
                            RichText::new(
                                self.i18n.tr_args(
                                    "search-item-title",
                                    &[("item", label.clone().into())],
                                ),
                            )
                            .strong(),
                        );
                    }
                    let hint = self.i18n.tr("palette-placeholder");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut pal.query)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY)
                            .event_filter(egui::EventFilter {
                                tab: true,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: true,
                            }),
                    );
                    let title = self.i18n.tr("palette-title");
                    r.widget_info(|| WidgetInfo::labeled(Role::SearchInput, true, title.clone()));
                    if pal.focus {
                        r.request_focus();
                        pal.focus = false;
                    }
                    if r.changed() {
                        pal.selected = 0;
                        pal.recall = None;
                        pal.note = None;
                    }
                    let note = pal.note.clone().or(typed_note.clone());
                    if let Some(n) = note {
                        ui.label(RichText::new(n).small().color(color(p.text_secondary)));
                    }
                    ui.add_space(4.0);
                    if rows.is_empty() {
                        ui.label(
                            RichText::new(self.i18n.tr("palette-empty"))
                                .color(color(p.text_secondary)),
                        );
                    }
                    egui::ScrollArea::vertical()
                        .max_height(380.0)
                        .show(ui, |ui| {
                            for (i, row) in rows.iter().enumerate() {
                                let on = i == pal.selected;
                                let text_color = if row.enabled {
                                    color(p.text_primary)
                                } else {
                                    color(p.text_secondary)
                                };
                                let mut label = egui::text::LayoutJob::default();
                                label.append(
                                    &row.label,
                                    0.0,
                                    egui::TextFormat::simple(
                                        egui::FontId::proportional(13.5),
                                        text_color,
                                    ),
                                );
                                let detail = if row.line.is_empty() {
                                    row.kind.clone()
                                } else {
                                    format!("{} · {}", row.kind, row.line)
                                };
                                label.append(
                                    &format!("\n{detail}"),
                                    0.0,
                                    egui::TextFormat::simple(
                                        egui::FontId::proportional(11.0),
                                        color(p.text_secondary),
                                    ),
                                );
                                let b = egui::Button::selectable(on, label)
                                    .shortcut_text(RichText::new(&row.keys).monospace())
                                    .min_size(egui::vec2(width - 16.0, 34.0));
                                let resp = ui.add(b);
                                let name = if row.enabled {
                                    row.label.clone()
                                } else {
                                    format!("{} ({})", row.label, self.i18n.tr("search-not-now"))
                                };
                                resp.widget_info(|| {
                                    WidgetInfo::selected(
                                        Role::ListBoxOption,
                                        row.enabled,
                                        on,
                                        name.clone(),
                                    )
                                });
                                if on && moved {
                                    resp.scroll_to_me(None);
                                }
                                if resp.clicked() {
                                    chosen = Some(row.clone());
                                }
                            }
                        });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(self.i18n.tr("search-footer"))
                            .small()
                            .color(color(p.text_secondary)),
                    );
                });
            });
        if let Some(row) = chosen {
            return !self.choose(ctx, pal, row);
        }
        true
    }

    /// The form of a tool's fields; `false` when the search closes.
    fn form_window(&mut self, ctx: &egui::Context, pal: &mut Palette) -> bool {
        let p = self.palette(ctx).clone();
        let (enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if esc {
            pal.form = None;
            pal.focus = true;
            return true;
        }
        let mut run = enter;
        let mut cancel = false;
        let screen = ctx.content_rect();
        let width = 600.0f32.min(screen.width() - 32.0);
        let Some(form) = pal.form.as_mut() else {
            return true;
        };
        let note = pal.note.clone();
        egui::Area::new(egui::Id::unique("command-palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                screen.center().x - width / 2.0,
                screen.top() + 72.0,
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    ui.label(RichText::new(&form.title).strong());
                    ui.label(
                        RichText::new(form.tool)
                            .small()
                            .monospace()
                            .color(color(p.text_secondary)),
                    );
                    if let Some(n) = note {
                        ui.label(RichText::new(n).small().color(color(p.text_secondary)));
                    }
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .max_height(360.0)
                        .show(ui, |ui| {
                            egui::Grid::new("search-form")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    let mut first = true;
                                    for (name, schema) in &form.fields {
                                        let shown = if form.required.contains(name) {
                                            format!("{} *", name.replace('_', " "))
                                        } else {
                                            name.replace('_', " ")
                                        };
                                        let l = ui.label(&shown);
                                        if let Some(d) = schema["description"].as_str() {
                                            l.on_hover_text(d);
                                        }
                                        let text = form.texts.entry(name.clone()).or_default();
                                        let choices = phrase::choices(schema);
                                        if !choices.is_empty() && !phrase::is_list(schema) {
                                            let none = self.i18n.tr("search-form-default");
                                            let current = if text.is_empty() {
                                                none.clone()
                                            } else {
                                                text.clone()
                                            };
                                            let r = egui::ComboBox::from_id_salt((
                                                "search-form",
                                                name.as_str(),
                                            ))
                                            .selected_text(current)
                                            .width(260.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(text.is_empty(), &none)
                                                    .clicked()
                                                {
                                                    text.clear();
                                                }
                                                for c in &choices {
                                                    if ui.selectable_label(text == c, c).clicked() {
                                                        *text = c.clone();
                                                    }
                                                }
                                            });
                                            r.response.widget_info(|| {
                                                WidgetInfo::labeled(
                                                    Role::ComboBox,
                                                    true,
                                                    shown.clone(),
                                                )
                                            });
                                        } else {
                                            let r = ui.add(
                                                egui::TextEdit::singleline(text)
                                                    .desired_width(260.0)
                                                    .hint_text(phrase::hint(schema)),
                                            );
                                            r.widget_info(|| {
                                                WidgetInfo::labeled(
                                                    Role::TextInput,
                                                    true,
                                                    shown.clone(),
                                                )
                                            });
                                            if first && form.focus {
                                                r.request_focus();
                                                form.focus = false;
                                            }
                                        }
                                        first = false;
                                        ui.end_row();
                                    }
                                });
                        });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(self.i18n.tr("search-form-run")).clicked() {
                            run = true;
                        }
                        if ui.button(self.i18n.tr("search-form-back")).clicked() {
                            cancel = true;
                        }
                        ui.label(
                            RichText::new(self.i18n.tr("search-form-footer"))
                                .small()
                                .color(color(p.text_secondary)),
                        );
                    });
                });
            });
        if cancel {
            pal.form = None;
            pal.focus = true;
            return true;
        }
        if run {
            let Some(form) = pal.form.as_ref() else {
                return true;
            };
            match self.form_input(form) {
                Ok(input) => {
                    let tool = form.tool;
                    self.remember(tool, None);
                    self.run_input(tool, input);
                    return false;
                }
                Err(e) => pal.note = Some(e),
            }
        }
        true
    }
}
