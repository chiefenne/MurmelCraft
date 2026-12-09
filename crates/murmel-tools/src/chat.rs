//! MurmelCraft's side of the chat (crate murmel-chat): the `chat.*`
//! tools, the kind of each tool for the approval rules, the host that
//! runs the assistant's calls through the registry, and the assistants
//! ("providers") a chat can talk to.
//!
//! The conversation lives in the session (`Session::chat`). The command
//! line and the MCP server run a turn to its end inside `chat.send`; the
//! window runs it on a thread of its own and pumps it every frame through
//! its own host, so the calls go the way the window's own clicks go.

use std::path::PathBuf;

use murmel_chat::{
    Answer, Brain, Conversation, Entry, Kind, Link, Outcome, Roots, Step, ToolHost, ToolInfo,
    TurnRequest,
};
use murmel_engine::Session;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Diagnostic, Envelope, Run, phrase, tools::parse};

/// The assistants a chat can talk to: id and name.
pub const PROVIDERS: &[(&str, &str)] = &[
    ("commands", "Typed commands (offline)"),
    ("claude-code", "Claude Code"),
    ("local", "Local model (Ollama, LM Studio, …)"),
    ("anthropic", "Claude API (your key)"),
    ("openai", "OpenAI API (your key)"),
    ("codex", "OpenAI Codex"),
];

/// The providers that take an API key.
pub const KEYED: &[&str] = &["anthropic", "openai"];

/// Claude Code's model aliases (code.claude.com, "Model configuration").
pub const CLAUDE_MODELS: &[&str] = &["sonnet", "opus", "haiku", "fable"];

/// The models to choose from for `provider`, and where they came from;
/// the local servers are asked (a quick request on this computer).
pub fn models_of(provider: &str, local_url: &str) -> Value {
    match provider {
        "claude-code" => json!({"models": CLAUDE_MODELS, "servers": []}),
        "anthropic" => json!({"models": murmel_chat::anthropic::MODELS, "servers": []}),
        "openai" => json!({"models": murmel_chat::responses::MODELS, "servers": []}),
        "local" => {
            let servers = murmel_chat::openai::local_servers(Some(local_url));
            json!({
                "models": servers.iter().flat_map(|s| s.models.clone()).collect::<Vec<_>>(),
                "servers": servers.iter().map(|s| json!({"name": s.name, "url": s.base, "models": s.models})).collect::<Vec<_>>(),
            })
        }
        _ => json!({"models": [], "servers": []}),
    }
}

/// Serve the chat's relay if this program was started as one (see
/// `murmel_chat::relay`); its exit code.
pub fn relay_if_asked() -> Option<i32> {
    murmel_chat::relay::run_if_asked()
}

/// What the assistant is told about MurmelCraft before your first line.
pub const SYSTEM: &str = "You drive MurmelCraft, the desktop viewer of KoflCraft meshes and \
FoehnCraft results, through its tools. Each tool's id names an area and a verb (view.fit, \
display.color_by, slice.set); where tool names cannot hold a dot they read view__fit. Paths are relative to the project folder; write new files in \
exports/, meshes/ or runs/ there. Call view.screenshot to see the view. Tools named kofl.* are KoflCraft's (the mesher: \
it writes meshes in meshes/), foehn.* are FoehnCraft's (the solver: it runs cases in runs/); open \
their results with mesh.open. Some calls wait for the \
person's approval; a refused call says so in its result: do not try it another way. Answer \
briefly, in the person's language.";

/// Why `id` cannot be chosen (not installed, unknown); a service
/// without its key yet can be: its key is typed once it is chosen.
pub fn choice_problem(id: &str) -> Option<String> {
    if KEYED.contains(&id) {
        None
    } else {
        provider_problem(id)
    }
}

/// The key of a keyed provider as the panel shows it: its last
/// characters and where it comes from (empty: none yet).
pub fn key_shown(id: &str) -> Option<(String, String)> {
    if !KEYED.contains(&id) {
        return None;
    }
    Some(match murmel_chat::keys::get(id) {
        Ok(Some((k, src))) => (murmel_chat::keys::masked(&k), src.id().to_string()),
        _ => (String::new(), String::new()),
    })
}

/// Whether `id` names a provider, and why it cannot be used now.
pub fn provider_problem(id: &str) -> Option<String> {
    if id == "claude-code" {
        murmel_chat::claude_code::problem()
    } else if id == "codex" {
        murmel_chat::codex::problem()
    } else if KEYED.contains(&id) {
        match murmel_chat::keys::source(id) {
            murmel_chat::keys::Source::None => Some(format!(
                "no API key for {id}: set {} or keep one with chat.set_key (Settings, Chat)",
                murmel_chat::keys::env_var(id).unwrap_or_default()
            )),
            _ => None,
        }
    } else if PROVIDERS.iter().any(|(p, _)| *p == id) {
        None
    } else {
        Some(format!(
            "no assistant {id}; choose one of {}",
            PROVIDERS
                .iter()
                .map(|(p, _)| *p)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

/// The kind of a MurmelCraft tool, where its files alone do not tell:
/// what replaces or closes what you have open and what changes your
/// settings asks first, as do long jobs (the maintainer's card of
/// 2026-12-09).
pub fn kind_of(id: &str) -> Option<Kind> {
    if crate::reads_only(id) {
        return Some(Kind::Look);
    }
    match id {
        "mesh.close" | "session.load" | "recent.clear" | "search.clear_history" => {
            Some(Kind::Overwrite)
        }
        "patch.rename" | "patch.set_role" | "patch.merge" | "patch.clear" | "patch.rest"
        | "patch.load" | "patch.undo" => Some(Kind::Overwrite),
        "export.movie" | "blocks.make" | "field.foehn_derive" => Some(Kind::Long),
        _ if id.starts_with("settings.") => Some(Kind::Overwrite),
        _ => None,
    }
}

/// The tools the assistant may call: every tool but the chat's own.
pub fn tool_infos() -> Vec<ToolInfo> {
    crate::tools()
        .iter()
        .filter(|t| !t.id.starts_with("chat."))
        .map(|t| ToolInfo {
            name: t.id.to_string(),
            description: t.summary.to_string(),
            schema: t.input_schema(),
            kind: kind_of(t.id),
            writes: t.outputs.iter().map(|s| s.to_string()).collect(),
            reads: t.reads.iter().map(|s| s.to_string()).collect(),
            core: CORE.contains(&t.id),
        })
        .collect()
}

/// The tools a model of the built-in loop gets at once; it finds the
/// others with tool search (the maintainer's card of 2026-12-09: a core
/// set plus search). A test checks each names a tool.
pub const CORE: &[&str] = &[
    "mesh.open",
    "mesh.info",
    "session.save",
    "session.load",
    "view.fit",
    "view.standard",
    "view.rotate",
    "view.zoom",
    "view.screenshot",
    "display.color_by",
    "display.render_mode",
    "display.visibility",
    "display.threshold",
    "field.list",
    "field.style",
    "clip.set",
    "clip.clear",
    "slice.set",
    "slice.clear",
    "iso.set",
    "arrows.set",
    "stream.set",
    "select.item",
    "inspect.quality",
    "export.image",
    "runs.open",
    "journal.undo",
    "help.get",
];

/// A call's input made ready: a screenshot without a path goes to a
/// file of its own, whose picture goes to the assistant.
pub fn prepare(tool: &str, input: Value) -> (Value, Option<PathBuf>) {
    let mut input = match input {
        Value::Null => json!({}),
        v => v,
    };
    if tool != "view.screenshot" {
        return (input, None);
    }
    let path = match input.get("path").and_then(Value::as_str) {
        Some(p) => PathBuf::from(p),
        None => {
            let p = std::env::temp_dir().join(format!(
                "murmel-chat-view-{}-{}.png",
                std::process::id(),
                SHOTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            if let Some(o) = input.as_object_mut() {
                o.insert("path".into(), json!(p));
            }
            p
        }
    };
    (input, Some(path))
}

static SHOTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What the chat keeps of a call's envelope: the result or the
/// diagnostics, one line, the picture made and the undo step.
pub fn outcome(e: &Envelope, shot: Option<PathBuf>, step: Option<usize>) -> Outcome {
    let ok = e.ok();
    let summary = if ok {
        let files: Vec<String> = e.result["files"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(|p| {
                        std::path::Path::new(p)
                            .file_name()
                            .map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned())
                    })
                    .collect()
            })
            .unwrap_or_default();
        if files.is_empty() {
            "done".to_string()
        } else {
            format!("wrote {}", files.join(", "))
        }
    } else {
        e.diagnostics
            .first()
            .map_or_else(|| "failed".into(), |d| format!("{}: {}", d.code, d.message))
    };
    let result = if ok {
        e.result.clone()
    } else {
        json!({"diagnostics": e.diagnostics})
    };
    let images = shot
        .filter(|_| ok)
        .and_then(|p| std::fs::read(p).ok())
        .into_iter()
        .collect();
    Outcome {
        ok,
        result,
        summary,
        images,
        step,
        seconds: e.seconds,
    }
}

/// The assistant's calls run on a session through the registry (the
/// command line, the MCP server, tests).
pub struct Host<'a> {
    pub session: &'a mut Session,
    /// The assistant answering (its tools differ).
    pub provider: String,
}

impl ToolHost for Host<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        tools_for(&self.provider, self.session)
    }

    fn call_later(
        &mut self,
        tool: &str,
        input: &Value,
        yours: bool,
    ) -> Option<murmel_chat::Deferred> {
        call_later(tool, input, yours)
    }

    fn roots(&self) -> Roots {
        self.session.chat_roots()
    }

    fn call(&mut self, tool: &str, input: Value) -> Outcome {
        let (input, shot) = prepare(tool, input);
        let steps = self.session.journal.undo.len();
        let e = crate::call(tool, input, self.session);
        let step =
            (self.session.journal.undo.len() > steps).then_some(self.session.journal.undo.len());
        outcome(&e, shot, step)
    }
}

// ---- KoflCraft and FoehnCraft (the hub) -----------------------------------

/// The programs' servers, shared by the window and the command line.
static HUB: std::sync::Mutex<Option<murmel_chat::hub::Hub>> = std::sync::Mutex::new(None);

/// Where the programs' own files go (FoehnCraft's action table and
/// journal), outside every project.
fn hub_state(s: &Session) -> std::path::PathBuf {
    s.config_dir
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join("murmelcraft"))
        .join("programs")
}

/// The tools of the assistant for `provider` in this session: all of
/// MurmelCraft's, and for an assistant that understands sentences the
/// tools of KoflCraft and FoehnCraft when they are installed (their
/// servers start for the project on first use).
pub fn tools_for(provider: &str, s: &Session) -> Vec<ToolInfo> {
    let mut infos = tool_infos();
    if provider == "commands" {
        return infos;
    }
    let Some(home) = s.chat_roots().home else {
        return infos;
    };
    let state = hub_state(s);
    if let Ok(mut h) = HUB.lock() {
        let hub = h.get_or_insert_with(Default::default);
        hub.ensure(&home, &state);
        infos.extend(murmel_chat::hub::tool_infos(&hub.servers));
    }
    infos
}

/// Start a program's tool (`kofl.…`, `foehn.…`) on a thread of its own;
/// none for MurmelCraft's own tools.
pub fn call_later(tool: &str, input: &Value, yours: bool) -> Option<murmel_chat::Deferred> {
    let (server, name, cancel) = {
        let h = HUB.lock().ok()?;
        let hub = h.as_ref()?;
        let (server, name) = hub.route(tool)?;
        (server, name, hub.cancel.clone())
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let progress = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let p = progress.clone();
    let input = input.clone();
    let spawned = std::thread::Builder::new()
        .name("murmel-hub-call".into())
        .spawn(move || {
            let o = server.call(&name, input, yours, &cancel, p);
            let _ = tx.send(o);
        });
    spawned.ok()?;
    Some(murmel_chat::Deferred {
        outcome: rx,
        progress,
    })
}

/// Stop the programs' calls under way.
pub fn stop_programs() {
    if let Ok(mut h) = HUB.lock()
        && let Some(hub) = h.as_mut()
    {
        hub.stop();
    }
}

/// The programs running for the chat: name, tools, and why one did not
/// start.
pub fn programs_json() -> Value {
    let Ok(h) = HUB.lock() else {
        return json!({});
    };
    let Some(hub) = h.as_ref() else {
        return json!({"running": [], "problems": []});
    };
    json!({
        "project": hub.home,
        "running": hub.servers.iter().map(|s| json!({"name": s.name, "prefix": s.prefix, "tools": s.tools.len()})).collect::<Vec<_>>(),
        "problems": hub.problems,
    })
}

/// Run `f` on the session's conversation with a host over the session.
fn with_host<T>(s: &mut Session, f: impl FnOnce(&mut Conversation, &mut Host<'_>) -> T) -> T {
    let provider = s.chat.provider.clone();
    let mut conv = std::mem::take(&mut s.chat);
    let out = f(
        &mut conv,
        &mut Host {
            session: s,
            provider,
        },
    );
    s.chat = conv;
    out
}

// ---- the offline assistant -------------------------------------------------

/// The offline assistant: each line you send is a typed command of the
/// palette (`slice z 0.3`, `view top`), read when it is sent. It needs no
/// network and no key, and answers what it did not understand.
struct Commands {
    steps: Vec<Step>,
    /// The number of the first call, so ids stay unique in a chat.
    first: usize,
}

impl Brain for Commands {
    fn turn(&mut self, _req: TurnRequest, link: &Link) -> Result<(), String> {
        for (i, s) in std::mem::take(&mut self.steps).into_iter().enumerate() {
            if link.stopped() {
                break;
            }
            match s {
                Step::Say(t) => link.say(&t),
                Step::Call(tool, input) => {
                    let id = format!("c{}", self.first + i);
                    if link.call(&id, &tool, input).is_none() {
                        break;
                    }
                }
                Step::Fail(m) => return Err(m),
                Step::Cost(usd) => link.cost(usd),
            }
        }
        Ok(())
    }
}

/// The verbs nearest to `word`, for a line that names none.
fn nearest(word: &str) -> Vec<String> {
    let mut scored: Vec<(f32, String)> = phrase::VERBS
        .iter()
        .map(|v| {
            (
                crate::search::word_score(word, v.words),
                v.words.to_string(),
            )
        })
        .filter(|(s, _)| *s > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(3).map(|(_, w)| w).collect()
}

/// The steps of the offline assistant for `text`: one call per line (or
/// per `;`), and a sentence for each line it cannot read.
pub fn command_steps(text: &str, s: &Session) -> Vec<Step> {
    let mut steps = Vec::new();
    for line in text
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        match phrase::parse(line, Some(s)) {
            Ok(t) if t.missing.is_empty() => steps.push(Step::Call(t.tool.into(), t.input)),
            Ok(t) => steps.push(Step::Say(format!(
                "`{line}`: {} also needs {}.\n\n",
                t.tool,
                t.missing.join(", ")
            ))),
            Err(phrase::Problem::NoTool) => {
                let first = phrase::split(line).into_iter().next().unwrap_or_default();
                let near = nearest(&first);
                let hint = if near.is_empty() {
                    String::new()
                } else {
                    format!(
                        " Did you mean {}?",
                        near.iter()
                            .map(|w| format!("`{w}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                steps.push(Step::Say(format!(
                    "`{line}` is no command I know.{hint} The offline assistant reads short \
                     commands such as `view top`, `slice z 0.3` or `hide outlet`; for \
                     sentences choose an assistant such as Claude Code.\n\n"
                )));
            }
            Err(phrase::Problem::Word(w)) => {
                steps.push(Step::Say(format!("`{line}`: “{w}” fits no field.\n\n")));
            }
            Err(phrase::Problem::Field(f)) => {
                steps.push(Step::Say(format!("`{line}`: there is no field “{f}”.\n\n")));
            }
            Err(phrase::Problem::Value { field, word }) => steps.push(Step::Say(format!(
                "`{line}`: {field} cannot be “{word}”.\n\n"
            ))),
        }
    }
    steps
}

/// The assistant for `provider`, made for the line `text`.
pub fn brain_for(
    provider: &str,
    text: &str,
    s: &mut Session,
) -> Result<Box<dyn Brain>, Diagnostic> {
    if let Some(m) = provider_problem(provider) {
        return Err(Diagnostic::new("CHAT001", m));
    }
    let first = s.chat.chat().map_or(1, |c| c.entries.len() + 1);
    match provider {
        "commands" => Ok(Box::new(Commands {
            steps: command_steps(text, s),
            first,
        })),
        "claude-code" => {
            let exe = murmel_chat::claude_code::find()
                .ok_or_else(|| Diagnostic::new("CHAT001", "Claude Code is not installed"))?;
            // the chat's own Claude Code session goes on
            let session = s.chat.chat().map(|c| c.session.clone()).unwrap_or_default();
            let mut b = murmel_chat::claude_code::ClaudeCode::new(exe, session);
            b.model = s.chat.models.get(provider).cloned();
            Ok(Box::new(b))
        }
        "local" => {
            let servers = murmel_chat::openai::local_servers(Some(&s.chat.local_url));
            let want = s.chat.models.get(provider).cloned();
            // the server with the model chosen, else the first that answers
            let server = servers
                .iter()
                .find(|sv| want.as_ref().is_some_and(|m| sv.models.contains(m)))
                .or(servers.first())
                .ok_or_else(|| {
                    Diagnostic::new(
                        "CHAT006",
                        "no local model server answers: start Ollama (port 11434) or LM Studio's server (port 1234), or name yours with settings.set_chat local_url",
                    )
                })?;
            let model = want
                .filter(|m| server.models.contains(m))
                .or_else(|| server.models.first().cloned())
                .ok_or_else(|| {
                    Diagnostic::new(
                        "CHAT006",
                        format!(
                            "{} has no model; download one (ollama pull qwen3)",
                            server.name
                        ),
                    )
                })?;
            Ok(Box::new(murmel_chat::openai::ChatCompletions {
                base: server.base.clone(),
                model,
                key: None,
                pictures: s.chat.pictures,
            }))
        }
        "codex" => {
            let exe = murmel_chat::codex::find()
                .ok_or_else(|| Diagnostic::new("CHAT001", "Codex is not installed"))?;
            // the chat's own Codex thread goes on
            let session = s.chat.chat().map(|c| c.session.clone()).unwrap_or_default();
            let mut b = murmel_chat::codex::Codex::new(exe, session);
            b.model = s.chat.models.get(provider).cloned();
            Ok(Box::new(b))
        }
        "anthropic" | "openai" => {
            let (key, _) = murmel_chat::keys::get(provider)
                .map_err(|m| Diagnostic::new("CHAT007", m))?
                .ok_or_else(|| Diagnostic::new("CHAT001", format!("no API key for {provider}")))?;
            let model = s.chat.models.get(provider).cloned();
            if provider == "anthropic" {
                Ok(Box::new(murmel_chat::anthropic::Messages {
                    key,
                    model: model.unwrap_or_else(|| murmel_chat::anthropic::MODELS[0].into()),
                    url: std::env::var("MURMEL_ANTHROPIC_URL")
                        .unwrap_or_else(|_| murmel_chat::anthropic::URL.into()),
                }))
            } else {
                Ok(Box::new(murmel_chat::responses::Responses {
                    key,
                    model: model.unwrap_or_else(|| murmel_chat::responses::MODELS[0].into()),
                    url: std::env::var("MURMEL_OPENAI_URL")
                        .unwrap_or_else(|_| murmel_chat::responses::URL.into()),
                    pictures: s.chat.pictures,
                }))
            }
        }
        _ => Err(Diagnostic::new(
            "CHAT001",
            format!("no assistant {provider}"),
        )),
    }
}

/// Whether each keyed provider has a key, where from and its last four
/// characters; never the key.
pub fn keys_json() -> Value {
    KEYED
        .iter()
        .map(|p| {
            let (source, shown) = match murmel_chat::keys::get(p) {
                Ok(Some((k, src))) => (src.id(), murmel_chat::keys::masked(&k)),
                Ok(None) => ("none", String::new()),
                Err(_) => ("unreadable", String::new()),
            };
            ((*p).to_string(), json!({"source": source, "key": shown}))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyInput {
    provider: String,
    key: Option<String>,
}

fn keyed(p: &str) -> Result<(), Diagnostic> {
    if KEYED.contains(&p) {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "TOOL002",
            format!("{p} takes no key; one of {}", KEYED.join(", ")),
        ))
    }
}

/// Keep an API key in the system's keychain. The result shows only its
/// last four characters.
pub(crate) fn chat_set_key(input: Value, _s: &mut Session) -> Run {
    let i: KeyInput = parse(input)?;
    keyed(&i.provider)?;
    let key = i
        .key
        .ok_or_else(|| Diagnostic::new("TOOL002", "key is missing"))?;
    murmel_chat::keys::set(&i.provider, &key).map_err(|m| Diagnostic::new("CHAT007", m))?;
    let mut out = json!({"provider": i.provider, "keys": keys_json()});
    if murmel_chat::keys::source(&i.provider) == murmel_chat::keys::Source::Env {
        out["warnings"] = json!([Diagnostic::new(
            "CHAT007",
            format!(
                "kept, but {} is set and wins over the keychain",
                murmel_chat::keys::env_var(&i.provider).unwrap_or_default()
            )
        )]);
    }
    Ok(out)
}

/// Take an API key out of the system's keychain.
pub(crate) fn chat_forget_key(input: Value, _s: &mut Session) -> Run {
    let i: KeyInput = parse(input)?;
    keyed(&i.provider)?;
    if i.key.is_some() {
        return Err(Diagnostic::new("TOOL002", "forget_key takes no key"));
    }
    let had = murmel_chat::keys::forget(&i.provider).map_err(|m| Diagnostic::new("CHAT007", m))?;
    Ok(json!({"provider": i.provider, "forgotten": had, "keys": keys_json()}))
}

// ---- the tools -------------------------------------------------------------

/// A chat as the tools return it.
fn chat_json(conv: &Conversation, id: u32, from: usize) -> Value {
    match conv.chats.iter().find(|c| c.id == id) {
        Some(c) => json!({
            "id": c.id,
            "title": c.title,
            "provider": c.provider,
            "entries": c.entries.get(from..).unwrap_or_default(),
            "tokens_in": c.tokens_in,
            "tokens_out": c.tokens_out,
        }),
        None => Value::Null,
    }
}

fn state_json(conv: &Conversation) -> Value {
    json!({
        "current": conv.current,
        "busy": conv.busy(),
        "waiting": conv.waiting().map(|(id, tool, kind)| json!({"call": id, "tool": tool, "kind": kind})),
        "provider": conv.provider,
        "pictures": conv.pictures,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInput {
    text: String,
    provider: Option<String>,
}

pub(crate) fn chat_send(input: Value, s: &mut Session) -> Run {
    let i: SendInput = parse(input)?;
    if s.chat.busy() {
        return Err(Diagnostic::new(
            "CHAT002",
            "the assistant is still answering; stop it first (chat.stop)",
        ));
    }
    let provider = i.provider.unwrap_or_else(|| s.chat.provider.clone());
    let provider = if provider.is_empty() {
        "commands".to_string()
    } else {
        provider
    };
    let brain = match s.chat.take_brain(&provider) {
        // a kept brain holds the provider's own session; the offline one
        // is made for each line
        Some(b) if provider != "commands" => b,
        _ => brain_for(&provider, &i.text, s)?,
    };
    // a new chat reads the rules beside the project
    if s.chat.chat().is_none_or(|c| c.entries.is_empty()) {
        load_rules(s)?;
    }
    if s.chat.system.is_empty() {
        s.chat.system = SYSTEM.into();
    }
    let from = s.chat.chat().map_or(0, |c| c.entries.len());
    with_host(s, |conv, host| {
        host.provider.clone_from(&provider);
        conv.send(&i.text, &provider, brain, host)
    })
    .map_err(|m| Diagnostic::new("CHAT002", m))?;
    let c = &s.chat;
    Ok(json!({
        "chat": chat_json(c, c.current, from),
        "state": state_json(c),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelsInput {
    provider: Option<String>,
}

pub(crate) fn chat_models(input: Value, s: &mut Session) -> Run {
    let i: ModelsInput = parse(input)?;
    let p = i.provider.unwrap_or_else(|| s.chat.provider.clone());
    let mut v = models_of(&p, &s.chat.local_url);
    v["provider"] = json!(p);
    v["chosen"] = json!(s.chat.models.get(&p));
    Ok(v)
}

pub(crate) fn chat_stop(_input: Value, s: &mut Session) -> Run {
    stop_programs();
    let stopped = s.chat.stop();
    Ok(json!({"stopped": stopped, "state": state_json(&s.chat)}))
}

pub(crate) fn chat_new(_input: Value, s: &mut Session) -> Run {
    let id = s.chat.new_chat();
    Ok(json!({"chat": id, "state": state_json(&s.chat)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectInput {
    id: u32,
}

pub(crate) fn chat_select(input: Value, s: &mut Session) -> Run {
    let i: SelectInput = parse(input)?;
    s.chat
        .select(i.id)
        .map_err(|m| Diagnostic::new("CHAT003", m))?;
    Ok(json!({"chat": i.id, "state": state_json(&s.chat)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerInput {
    call: String,
    answer: String,
}

pub(crate) fn chat_answer(input: Value, s: &mut Session) -> Run {
    let i: AnswerInput = parse(input)?;
    let a = Answer::parse(&i.answer).ok_or_else(|| {
        Diagnostic::new(
            "TOOL002",
            format!("answer {} is not once, always or refuse", i.answer),
        )
    })?;
    let r = with_host(s, |conv, host| conv.answer(&i.call, a, host));
    match r {
        Ok(()) => Ok(json!({"call": i.call, "answer": a, "state": state_json(&s.chat)})),
        // allowed, but the rules file could not be written
        Err(m) if m.starts_with("allowed") => Ok(json!({
            "call": i.call,
            "answer": a,
            "warnings": [Diagnostic::new("CHAT004", m)],
            "state": state_json(&s.chat),
        })),
        Err(m) => Err(Diagnostic::new("CHAT003", m)),
    }
}

pub(crate) fn chat_list(_input: Value, s: &mut Session) -> Run {
    let chats: Vec<Value> = s
        .chat
        .chats
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "title": c.title,
                "provider": c.provider,
                "entries": c.entries.len(),
            })
        })
        .collect();
    let roots = s.chat_roots();
    Ok(json!({
        "chats": chats,
        "state": state_json(&s.chat),
        "providers": PROVIDERS.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>(),
        "project": roots.home,
        "keys": keys_json(),
        "programs": programs_json(),
        "cost_cap_usd": s.chat.cost_cap_usd,
        "rules": s.chat.rules.kinds.iter().map(|(k, r)| (k.id().to_string(), json!(r))).collect::<serde_json::Map<_, _>>(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowInput {
    id: Option<u32>,
    from: Option<usize>,
}

pub(crate) fn chat_show(input: Value, s: &mut Session) -> Run {
    let i: ShowInput = parse(input)?;
    let id = i.id.unwrap_or(s.chat.current);
    let c = chat_json(&s.chat, id, i.from.unwrap_or(0));
    // no chat yet: nothing to show, which is no failure
    if c.is_null() && i.id.is_some() {
        return Err(Diagnostic::new("CHAT003", format!("no chat {id}")));
    }
    Ok(json!({"chat": c, "state": state_json(&s.chat)}))
}

/// The entries of the chat shown that are answers or notes, as text
/// (the command line prints them after `chat.send`).
pub fn transcript(entries: &[Entry]) -> String {
    let mut out = String::new();
    for e in entries {
        match e {
            Entry::User { text } => out.push_str(&format!("> {text}\n")),
            Entry::Assistant { text } => out.push_str(&format!("{}\n", text.trim_end())),
            Entry::Call {
                tool,
                summary,
                state,
                ..
            } => out.push_str(&format!("  [{tool}] {state:?}: {summary}\n")),
            Entry::Ask { tool, answer, .. } => {
                out.push_str(&format!("  [{tool}] asked: {answer:?}\n"));
            }
            Entry::Note { text, .. } => out.push_str(&format!("  ({text})\n")),
        }
    }
    out
}

/// The rules beside the project, read when a chat starts there.
pub fn load_rules(s: &mut Session) -> Result<(), Diagnostic> {
    if let Some(home) = s.chat_roots().home {
        s.chat.rules =
            murmel_chat::Rules::read(&home).map_err(|m| Diagnostic::new("CHAT005", m))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: every tool the assistant may call has a kind that the
    /// rules can judge, and the chat's own tools are not among them (a
    /// chat calling chat.send would wait on itself).
    #[test]
    fn the_assistant_sees_every_tool_but_the_chats() {
        let infos = tool_infos();
        assert!(infos.iter().all(|t| !t.name.starts_with("chat.")));
        assert!(infos.iter().any(|t| t.name == "view.fit"));
        assert_eq!(kind_of("view.fit"), None);
        assert_eq!(kind_of("view.get_camera"), Some(Kind::Look));
        assert_eq!(kind_of("mesh.close"), Some(Kind::Overwrite));
        assert_eq!(kind_of("settings.set_theme"), Some(Kind::Overwrite));
        assert_eq!(kind_of("export.movie"), Some(Kind::Long));
        for c in CORE {
            assert!(crate::find(c).is_some(), "{c}");
        }
    }

    /// Invariant: the offline assistant runs each typed line as its
    /// tool, says what it cannot read, and a headless chat refuses what
    /// would ask (nobody can answer). The panel's two examples are
    /// lines it reads.
    #[test]
    fn the_offline_assistant_runs_typed_lines() {
        let mut s = Session::new(murmel_engine::Tokens::builtin().unwrap());
        let mesh = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu");
        assert!(crate::call("mesh.open", json!({"path": mesh}), &mut s).ok());
        let e = crate::call(
            "chat.send",
            json!({"text": "view top; fit\nbanana split"}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        let entries = e.result["chat"]["entries"].as_array().unwrap();
        let calls: Vec<&str> = entries
            .iter()
            .filter(|x| x["entry"] == "call")
            .map(|x| x["tool"].as_str().unwrap())
            .collect();
        assert_eq!(calls, ["view.standard", "view.fit"]);
        assert!(
            entries
                .iter()
                .all(|x| x["entry"] != "call" || x["state"] == "finished")
        );
        let said = entries
            .iter()
            .filter(|x| x["entry"] == "assistant")
            .map(|x| x["text"].as_str().unwrap())
            .collect::<String>();
        assert!(said.contains("`banana split` is no command"), "{said}");
        // each call that changed the view is its own undo step
        assert!(entries.iter().any(|x| x["step"].is_number()));
        // closing asks, and headless nobody answers
        let e = crate::call("chat.send", json!({"text": "mesh.close"}), &mut s);
        let entries = e.result["chat"]["entries"].as_array().unwrap();
        assert!(
            entries
                .iter()
                .any(|x| x["entry"] == "call" && x["state"] == "refused")
        );
        assert!(s.mesh.is_some());
        for line in ["view top; fit", "slice z 0.3; threshold 70"] {
            assert!(
                command_steps(line, &s)
                    .iter()
                    .all(|st| matches!(st, Step::Call(..))),
                "{line}"
            );
        }
        let e = crate::call("chat.list", json!({}), &mut s);
        assert_eq!(e.result["chats"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn unknown_providers_are_named() {
        assert!(provider_problem("commands").is_none());
        assert!(provider_problem("hal").unwrap().contains("commands"));
    }

    /// Invariant: an API key is kept and forgotten through the tools, and
    /// no result ever holds it whole (only its last four characters); a
    /// service without a key can be chosen but not asked, and the cost
    /// cap is set and refused when negative. Breaks when a key leaks into
    /// a result or a keyed service cannot be chosen to type its key.
    /// Keys stay in memory here: tests never touch the real keychain.
    #[test]
    fn keys_are_kept_without_showing_them() {
        murmel_chat::keys::use_memory_store();
        let mut s = Session::new(murmel_engine::Tokens::builtin().unwrap());
        let key = "sk-ant-secret-0123456789wxyz";
        if std::env::var("ANTHROPIC_API_KEY").is_err() {
            assert!(
                provider_problem("anthropic")
                    .unwrap()
                    .contains("ANTHROPIC_API_KEY")
            );
            assert!(choice_problem("anthropic").is_none());
            assert_eq!(key_shown("anthropic"), Some((String::new(), String::new())));
        }
        let e = crate::call(
            "chat.set_key",
            json!({"provider": "anthropic", "key": key}),
            &mut s,
        );
        assert!(e.ok(), "{e:?}");
        let text = serde_json::to_string(&e).unwrap();
        assert!(!text.contains("secret"), "{text}");
        if std::env::var("ANTHROPIC_API_KEY").is_err() {
            assert_eq!(e.result["keys"]["anthropic"]["key"], "…wxyz");
            assert!(provider_problem("anthropic").is_none());
            let l = crate::call("chat.list", json!({}), &mut s);
            assert_eq!(l.result["keys"]["anthropic"]["source"], "keychain");
            assert!(!serde_json::to_string(&l).unwrap().contains("secret"));
        }
        assert!(
            !crate::call(
                "chat.set_key",
                json!({"provider": "local", "key": "x"}),
                &mut s
            )
            .ok()
        );
        let f = crate::call("chat.forget_key", json!({"provider": "anthropic"}), &mut s);
        assert_eq!(f.result["forgotten"], true);
        assert!(!crate::call("settings.set_chat", json!({"cost_cap_usd": -1.0}), &mut s).ok());
        crate::call("settings.set_chat", json!({"cost_cap_usd": 2.5}), &mut s);
        assert!((s.chat.cost_cap_usd - 2.5).abs() < 1e-12);
    }
}
