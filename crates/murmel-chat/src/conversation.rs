//! The conversation: the chats, the turn under way and its questions.
//! A turn runs its brain on a thread of its own; [`Conversation::pump`]
//! (each frame in a window, in a loop on the command line) takes what the
//! brain sent, judges every tool call ([`crate::policy::judge`]) and runs,
//! asks or refuses it through the [`ToolHost`] — the one place every call
//! of every brain passes (the maintainer's card "MurmelCraft is the hub").

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::brain::{Brain, Event, Link, Message, ToolAnswer, ToolSpec, TurnRequest};
use crate::model::{Answer, CallState, Chat, Entry, title_of};
use crate::policy::{Judged, Kind, Roots, Rule, Rules, ToolInfo, judge};

/// Tool calls one turn may make; past them every call is refused, so a
/// brain that loops cannot run on.
pub const MAX_CALLS: usize = 60;

/// A tool result is cut to this many characters for the brain.
pub const MAX_RESULT_CHARS: usize = 12_000;

/// What a tool call did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    /// The result envelope.
    pub result: Value,
    /// One line for the chat's row.
    pub summary: String,
    pub images: Vec<Vec<u8>>,
    /// The undo step it made (MurmelCraft), counted from 1.
    pub step: Option<usize>,
    pub seconds: f64,
}

/// Where the tools of a chat live: MurmelCraft's own registry, or the
/// programs' MCP servers.
pub trait ToolHost {
    /// Every tool, with its kind and path fields.
    fn tools(&self) -> Vec<ToolInfo>;
    /// The folders the assistant may use now.
    fn roots(&self) -> Roots;
    /// Run a call already judged and allowed (paths absolute).
    fn call(&mut self, tool: &str, input: Value) -> Outcome;
    /// Start a call that takes long elsewhere (a KoflCraft build, a
    /// FoehnCraft run) and return at once; none: run it with
    /// [`ToolHost::call`]. `asked` says the person allowed it (or the
    /// rules allow its kind without asking: false).
    fn call_later(&mut self, _tool: &str, _input: &Value, _asked: bool) -> Option<Deferred> {
        None
    }
}

/// A call under way elsewhere: its outcome when it comes, and the last
/// word of its progress.
pub struct Deferred {
    pub outcome: Receiver<Outcome>,
    pub progress: Arc<std::sync::Mutex<String>>,
}

/// A deferred call the turn waits for.
struct Running {
    id: String,
    tool: String,
    judged: Judged,
    started: Instant,
    /// In a mutex only so the session stays `Sync` (only `pump` reads).
    outcome: std::sync::Mutex<Receiver<Outcome>>,
    progress: Arc<std::sync::Mutex<String>>,
    shown: String,
}

/// A call waiting for your answer.
#[derive(Clone, Debug)]
struct Pending {
    id: String,
    tool: String,
    judged: Judged,
}

struct Turn {
    chat: u32,
    provider: String,
    /// In a mutex only so the session stays `Sync` (only `pump` reads).
    events: std::sync::Mutex<Receiver<Event>>,
    answers: Sender<ToolAnswer>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<Box<dyn Brain>>>,
    tools: HashMap<String, ToolInfo>,
    pending: Option<Pending>,
    /// A deferred call under way; the brain waits for it.
    running: Option<Running>,
    calls: usize,
}

/// The chats and the turn under way.
pub struct Conversation {
    pub chats: Vec<Chat>,
    /// The id of the chat shown.
    pub current: u32,
    pub rules: Rules,
    /// The provider new turns go to (`commands`, `claude-code`, …).
    pub provider: String,
    /// Whether pictures may go to the assistant (card of 2026-12-09:
    /// on, with a switch).
    pub pictures: bool,
    /// The model chosen for each provider that has several (`local` →
    /// `qwen3`, `claude-code` → `sonnet`); none: the provider's default.
    pub models: std::collections::BTreeMap<String, String>,
    /// A local server you named (its base URL up to `/v1`); empty: the
    /// first of Ollama and LM Studio that answers.
    pub local_url: String,
    /// The most a chat may cost in US dollars; a turn that passes it is
    /// stopped and the chat takes no more turns (card of 2026-12-09:
    /// tokens and cost, an optional cap). 0: no cap.
    pub cost_cap_usd: f64,
    /// Run turns on their own thread and return at once (the window);
    /// off, `send` waits for the answer and refuses every question, as
    /// nobody is there to answer (the command line).
    pub background: bool,
    /// What the assistant is told about the programs.
    pub system: String,
    turn: Option<Turn>,
    /// The brain of the last turn, kept for the next (it may hold the
    /// provider's own session).
    idle: Option<(String, u32, Box<dyn Brain>)>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Default for Conversation {
    fn default() -> Self {
        Self {
            chats: Vec::new(),
            current: 0,
            rules: Rules::default(),
            provider: String::new(),
            pictures: true,
            models: Default::default(),
            local_url: String::new(),
            cost_cap_usd: 0.0,
            background: false,
            system: String::new(),
            turn: None,
            idle: None,
            wake: Arc::new(|| {}),
        }
    }
}

/// A copy keeps the chats and settings, not the turn under way.
impl Clone for Conversation {
    fn clone(&self) -> Self {
        Self {
            chats: self.chats.clone(),
            current: self.current,
            rules: self.rules.clone(),
            provider: self.provider.clone(),
            pictures: self.pictures,
            models: self.models.clone(),
            local_url: self.local_url.clone(),
            cost_cap_usd: self.cost_cap_usd,
            background: self.background,
            system: self.system.clone(),
            turn: None,
            idle: None,
            wake: self.wake.clone(),
        }
    }
}

impl std::fmt::Debug for Conversation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Conversation")
            .field("chats", &self.chats.len())
            .field("current", &self.current)
            .field("provider", &self.provider)
            .field("busy", &self.busy())
            .finish()
    }
}

/// The text of a tool result for the brain, cut when long.
fn result_text(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() <= MAX_RESULT_CHARS {
        return s;
    }
    let cut: String = s.chars().take(MAX_RESULT_CHARS).collect();
    format!(
        "{cut} … (cut: the result has {} characters)",
        s.chars().count()
    )
}

impl Conversation {
    /// Ask the window to draw again when the brain sends something.
    pub fn set_wake(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.wake = wake;
    }

    pub fn busy(&self) -> bool {
        self.turn.is_some()
    }

    /// The call waiting for your answer, if any: its id, tool and kind.
    pub fn waiting(&self) -> Option<(&str, &str, Kind)> {
        let p = self.turn.as_ref()?.pending.as_ref()?;
        Some((&p.id, &p.tool, p.judged.kind))
    }

    pub fn chat(&self) -> Option<&Chat> {
        self.chats.iter().find(|c| c.id == self.current)
    }

    fn chat_by(&mut self, id: u32) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|c| c.id == id)
    }

    /// Start a new chat (the empty one shown stays in use) and show it.
    pub fn new_chat(&mut self) -> u32 {
        if let Some(c) = self.chat()
            && c.entries.is_empty()
        {
            return c.id;
        }
        let id = self.chats.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        self.chats.push(Chat {
            id,
            ..Default::default()
        });
        self.current = id;
        id
    }

    /// Show the chat with `id`.
    pub fn select(&mut self, id: u32) -> Result<(), String> {
        if self.chats.iter().any(|c| c.id == id) {
            self.current = id;
            Ok(())
        } else {
            Err(format!("no chat {id}"))
        }
    }

    /// Put chats read from a file in place of these (no turn may run).
    pub fn restore(&mut self, chats: Vec<Chat>) {
        self.stop();
        self.current = chats.last().map_or(0, |c| c.id);
        self.chats = chats;
    }

    /// The history of a chat in the brains' form: what was said, and the
    /// calls that ended with their results.
    pub fn history(chat: &Chat) -> Vec<Message> {
        let mut out = Vec::new();
        for e in &chat.entries {
            match e {
                Entry::User { text } => out.push(Message::User(text.clone())),
                Entry::Assistant { text } => out.push(Message::Assistant(text.clone())),
                Entry::Call {
                    id,
                    tool,
                    input,
                    state,
                    summary,
                    result,
                    ..
                } if !matches!(state, CallState::Waiting | CallState::Running) => {
                    out.push(Message::Call {
                        id: id.clone(),
                        tool: tool.clone(),
                        input: input.clone(),
                    });
                    let content = if result.is_null() {
                        summary.clone()
                    } else {
                        result_text(result)
                    };
                    out.push(Message::Result {
                        id: id.clone(),
                        content,
                        is_error: *state != CallState::Finished,
                    });
                }
                _ => {}
            }
        }
        out
    }

    /// Send `text` to `brain` in the chat shown (a new chat when none).
    /// In the background it returns at once; otherwise it waits for the
    /// whole answer, running the calls through `host`.
    pub fn send(
        &mut self,
        text: &str,
        provider: &str,
        brain: Box<dyn Brain>,
        host: &mut dyn ToolHost,
    ) -> Result<(), String> {
        if self.busy() {
            return Err("the assistant is still answering; stop it first".into());
        }
        let text = text.trim();
        if text.is_empty() {
            return Err("nothing to send".into());
        }
        if self.chat().is_none() {
            self.new_chat();
        }
        let current = self.current;
        let cap = self.cost_cap_usd;
        let chat = self.chat_by(current).ok_or_else(|| "no chat".to_string())?;
        if cap > 0.0 && chat.cost_usd >= cap {
            return Err(format!(
                "this chat has cost ${:.2}, at its cap of ${cap:.2}; start a new chat \
                 or raise the cap in Settings",
                chat.cost_usd
            ));
        }
        if chat.title.is_empty() {
            chat.title = title_of(text);
        }
        chat.provider = provider.into();
        chat.entries.push(Entry::User { text: text.into() });
        let history = Self::history(chat);
        let infos = host.tools();
        let req = TurnRequest {
            system: self.system.clone(),
            history,
            tools: infos
                .iter()
                .map(|t| ToolSpec {
                    name: t.name.clone(),
                    description: t.description.clone(),
                    schema: t.schema.clone(),
                    core: t.core,
                })
                .collect(),
        };
        let (etx, erx) = mpsc::channel();
        let (atx, arx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let link = Link::new(etx.clone(), arx, stop.clone(), self.wake.clone());
        let mut brain = brain;
        let handle = std::thread::Builder::new()
            .name("murmel-chat-turn".into())
            .spawn(move || {
                let end = match brain.turn(req, &link) {
                    Ok(()) => Event::Done,
                    Err(m) => Event::Failed(m),
                };
                let _ = etx.send(end);
                brain
            })
            .map_err(|e| format!("cannot start the turn: {e}"))?;
        (self.wake)();
        self.turn = Some(Turn {
            chat: current,
            provider: provider.into(),
            events: std::sync::Mutex::new(erx),
            answers: atx,
            stop,
            handle: Some(handle),
            tools: infos.into_iter().map(|t| (t.name.clone(), t)).collect(),
            pending: None,
            running: None,
            calls: 0,
        });
        if !self.background {
            while self.busy() {
                if !self.pump(host) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        Ok(())
    }

    /// The brain kept from the last turn with `provider` in the chat
    /// shown, if any; one of another chat or provider is dropped.
    pub fn take_brain(&mut self, provider: &str) -> Option<Box<dyn Brain>> {
        match self.idle.take() {
            Some((p, c, b)) if p == provider && c == self.current => Some(b),
            _ => None,
        }
    }

    /// Take what the brain sent and act on it; whether anything changed.
    pub fn pump(&mut self, host: &mut dyn ToolHost) -> bool {
        let mut changed = false;
        loop {
            let Some(turn) = &self.turn else {
                return changed;
            };
            if turn.running.is_some() {
                match self.poll_running() {
                    Some(c) => {
                        changed |= c;
                        if self.turn.as_ref().is_some_and(|t| t.running.is_some()) {
                            return changed;
                        }
                        continue;
                    }
                    None => return changed,
                }
            }
            if turn.pending.is_some() {
                if self.background {
                    return changed;
                }
                // Nobody can answer here: refuse, and say how to allow.
                if let Some(p) = self.turn.as_mut().and_then(|t| t.pending.take()) {
                    let why = format!(
                        "refused: {} needs your answer, and nobody can answer here; \
                         allow the kind {} in murmel-agents.toml to let it run",
                        p.tool,
                        p.judged.kind.id()
                    );
                    self.close_ask(&p, Answer::Refuse);
                    self.refuse(&p.id, &why);
                }
                changed = true;
                continue;
            }
            let got = match turn.events.lock() {
                Ok(rx) => rx.try_recv(),
                Err(_) => Err(mpsc::TryRecvError::Disconnected),
            };
            let ev = match got {
                Ok(e) => e,
                Err(mpsc::TryRecvError::Empty) => return changed,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Event::Failed("the assistant's thread ended without an answer".into())
                }
            };
            changed = true;
            let chat_id = turn.chat;
            match ev {
                Event::Text(t) => {
                    if let Some(c) = self.chat_by(chat_id) {
                        c.say(&t);
                    }
                }
                Event::Usage { input, output } => {
                    if let Some(c) = self.chat_by(chat_id) {
                        c.tokens_in += input;
                        c.tokens_out += output;
                    }
                }
                Event::Cost(usd) => {
                    let cap = self.cost_cap_usd;
                    let mut over = None;
                    if let Some(c) = self.chat_by(chat_id) {
                        c.cost_usd += usd;
                        if cap > 0.0 && c.cost_usd >= cap {
                            over = Some(c.cost_usd);
                        }
                    }
                    if let Some(spent) = over {
                        self.stop();
                        self.push(
                            chat_id,
                            Entry::Note {
                                text: format!("stopped at the cost cap: ${spent:.2} of ${cap:.2}"),
                                problem: true,
                            },
                        );
                        return true;
                    }
                }
                Event::Session(id) => {
                    if let Some(c) = self.chat_by(chat_id) {
                        c.session = id;
                    }
                }
                Event::Call { id, tool, input } => self.on_call(id, tool, input, host),
                Event::Done => self.end(None),
                Event::Failed(m) => self.end(Some(m)),
            }
        }
    }

    fn on_call(&mut self, id: String, tool: String, input: Value, host: &mut dyn ToolHost) {
        let Some(turn) = self.turn.as_mut() else {
            return;
        };
        turn.calls += 1;
        let chat = turn.chat;
        let Some(info) = turn.tools.get(&tool).cloned() else {
            self.push(
                chat,
                Entry::Call {
                    id: id.clone(),
                    tool: tool.clone(),
                    input,
                    state: CallState::Failed,
                    kind: Kind::Look,
                    summary: format!("no tool {tool}"),
                    result: Value::Null,
                    seconds: 0.0,
                    step: None,
                },
            );
            self.answer_brain(
                &id,
                json!({"error": format!("no tool {tool}")}),
                true,
                Vec::new(),
            );
            return;
        };
        let judged = judge(&info, &input, &host.roots());
        let over = turn.calls > MAX_CALLS;
        let rule = if over {
            Rule::Refuse
        } else {
            self.rules.rule(judged.kind)
        };
        match rule {
            Rule::Allow => {
                // these kinds ask by default: allowed here, you allowed
                // them for good
                let yours = matches!(judged.kind, Kind::Overwrite | Kind::Long);
                self.run(chat, &id, &tool, judged, yours, host);
            }
            Rule::Refuse => {
                let why = if over {
                    format!("refused: more than {MAX_CALLS} calls in one turn")
                } else {
                    format!("refused: {}", judged.why)
                };
                self.push(
                    chat,
                    Entry::Call {
                        id: id.clone(),
                        tool,
                        input: judged.input,
                        state: CallState::Refused,
                        kind: judged.kind,
                        summary: why.clone(),
                        result: Value::Null,
                        seconds: 0.0,
                        step: None,
                    },
                );
                self.answer_brain(&id, json!({"refused": why}), true, Vec::new());
            }
            Rule::Ask => {
                self.push(
                    chat,
                    Entry::Call {
                        id: id.clone(),
                        tool: tool.clone(),
                        input: judged.input.clone(),
                        state: CallState::Waiting,
                        kind: judged.kind,
                        summary: String::new(),
                        result: Value::Null,
                        seconds: 0.0,
                        step: None,
                    },
                );
                self.push(
                    chat,
                    Entry::Ask {
                        id: id.clone(),
                        tool: tool.clone(),
                        kind: judged.kind,
                        why: judged.why.clone(),
                        answer: None,
                    },
                );
                if let Some(t) = self.turn.as_mut() {
                    t.pending = Some(Pending { id, tool, judged });
                }
            }
        }
    }

    fn push(&mut self, chat: u32, e: Entry) {
        if let Some(c) = self.chat_by(chat) {
            c.entries.push(e);
        }
    }

    fn answer_brain(&self, id: &str, content: Value, is_error: bool, images: Vec<Vec<u8>>) {
        if let Some(t) = &self.turn {
            let _ = t.answers.send(ToolAnswer {
                id: id.into(),
                content,
                is_error,
                images,
            });
        }
    }

    /// Run an allowed call and answer the brain; `asked`: you allowed it
    /// on its card.
    fn run(
        &mut self,
        chat: u32,
        id: &str,
        tool: &str,
        judged: Judged,
        asked: bool,
        host: &mut dyn ToolHost,
    ) {
        // the folders a write goes to are made first
        if let Some(info) = self.turn.as_ref().and_then(|t| t.tools.get(tool)) {
            for f in &info.writes {
                if let Some(p) = judged.input.get(f).and_then(Value::as_str)
                    && let Some(dir) = std::path::Path::new(p).parent()
                {
                    let _ = std::fs::create_dir_all(dir);
                }
            }
        }
        let start = Instant::now();
        if let Some(deferred) = host.call_later(tool, &judged.input, asked) {
            let entry = Entry::Call {
                id: id.into(),
                tool: tool.into(),
                input: judged.input.clone(),
                state: CallState::Running,
                kind: judged.kind,
                summary: String::new(),
                result: Value::Null,
                seconds: 0.0,
                step: None,
            };
            let replaced = self.chat_by(chat).and_then(|c| c.call_mut(id)).map(|e| {
                *e = entry.clone();
            });
            if replaced.is_none() {
                self.push(chat, entry);
            }
            if let Some(t) = self.turn.as_mut() {
                t.running = Some(Running {
                    id: id.into(),
                    tool: tool.into(),
                    judged,
                    started: start,
                    outcome: std::sync::Mutex::new(deferred.outcome),
                    progress: deferred.progress,
                    shown: String::new(),
                });
            }
            return;
        }
        let mut o = host.call(tool, judged.input.clone());
        if o.seconds == 0.0 {
            o.seconds = start.elapsed().as_secs_f64();
        }
        self.finish(chat, id, tool, judged, o);
    }

    /// Look at the deferred call: its progress, or its outcome, which
    /// finishes it. None: nothing changed.
    fn poll_running(&mut self) -> Option<bool> {
        let t = self.turn.as_mut()?;
        let chat = t.chat;
        let r = t.running.as_mut()?;
        let got = match r.outcome.lock() {
            Ok(rx) => rx.try_recv(),
            Err(_) => Err(mpsc::TryRecvError::Disconnected),
        };
        match got {
            Ok(mut o) => {
                let Some(r) = self.turn.as_mut().and_then(|t| t.running.take()) else {
                    return Some(true);
                };
                if o.seconds == 0.0 {
                    o.seconds = r.started.elapsed().as_secs_f64();
                }
                self.finish(chat, &r.id, &r.tool, r.judged, o);
                Some(true)
            }
            Err(mpsc::TryRecvError::Empty) => {
                let now = r.progress.lock().map(|p| p.clone()).unwrap_or_default();
                if now == r.shown {
                    return None;
                }
                r.shown.clone_from(&now);
                let id = r.id.clone();
                if let Some(Entry::Call { summary, .. }) =
                    self.chat_by(chat).and_then(|c| c.call_mut(&id))
                {
                    *summary = now;
                }
                Some(true)
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                let r = self.turn.as_mut().and_then(|t| t.running.take())?;
                let o = Outcome {
                    ok: false,
                    result: json!({"error": "the call ended without an answer"}),
                    summary: "ended without an answer".into(),
                    seconds: r.started.elapsed().as_secs_f64(),
                    ..Default::default()
                };
                self.finish(chat, &r.id, &r.tool, r.judged, o);
                Some(true)
            }
        }
    }

    /// Show a call's outcome and answer the brain.
    fn finish(&mut self, chat: u32, id: &str, tool: &str, judged: Judged, mut o: Outcome) {
        let images = if self.pictures {
            std::mem::take(&mut o.images)
        } else {
            Vec::new()
        };
        let entry = Entry::Call {
            id: id.into(),
            tool: tool.into(),
            input: judged.input,
            state: if o.ok {
                CallState::Finished
            } else {
                CallState::Failed
            },
            kind: judged.kind,
            summary: o.summary,
            result: o.result.clone(),
            seconds: o.seconds,
            step: o.step,
        };
        // a call that waited replaces its waiting row
        let replaced = self.chat_by(chat).and_then(|c| c.call_mut(id)).map(|e| {
            *e = entry.clone();
        });
        if replaced.is_none() {
            self.push(chat, entry);
        }
        self.answer_brain(id, o.result, !o.ok, images);
    }

    fn refuse(&mut self, id: &str, why: &str) {
        let Some(chat) = self.turn.as_ref().map(|t| t.chat) else {
            return;
        };
        if let Some(Entry::Call { state, summary, .. }) =
            self.chat_by(chat).and_then(|c| c.call_mut(id))
        {
            *state = CallState::Refused;
            *summary = why.into();
        }
        self.answer_brain(id, json!({ "refused": why }), true, Vec::new());
    }

    fn close_ask(&mut self, p: &Pending, a: Answer) {
        let Some(chat) = self.turn.as_ref().map(|t| t.chat) else {
            return;
        };
        if let Some(Entry::Ask { answer, .. }) = self.chat_by(chat).and_then(|c| c.ask_mut(&p.id)) {
            *answer = Some(a);
        }
    }

    /// Your answer to the question about call `id`. "Always" also allows
    /// the kind from now on and writes the rules beside the session; the
    /// result says whether they were written.
    pub fn answer(&mut self, id: &str, a: Answer, host: &mut dyn ToolHost) -> Result<(), String> {
        let p = match self.turn.as_mut().and_then(|t| t.pending.take()) {
            Some(p) if p.id == id => p,
            Some(other) => {
                if let Some(t) = self.turn.as_mut() {
                    t.pending = Some(other);
                }
                return Err(format!("no question about call {id} is open"));
            }
            None => return Err(format!("no question about call {id} is open")),
        };
        self.close_ask(&p, a);
        let mut problem = None;
        match a {
            Answer::Refuse => {
                self.refuse(&p.id, "refused by you");
                return Ok(());
            }
            Answer::Always => {
                self.rules.kinds.insert(p.judged.kind, Rule::Allow);
                if let Some(home) = host.roots().home
                    && let Err(e) = self.rules.write(&home)
                {
                    problem = Some(e);
                }
            }
            Answer::Once => {}
        }
        let chat = self.turn.as_ref().map_or(self.current, |t| t.chat);
        self.run(chat, &p.id, &p.tool, p.judged, true, host);
        match problem {
            Some(e) => Err(format!("allowed for this session only: {e}")),
            None => Ok(()),
        }
    }

    /// Stop the turn: a waiting call is refused, the brain is told to
    /// end and its thread is left to finish on its own.
    pub fn stop(&mut self) -> bool {
        let Some(t) = &self.turn else { return false };
        t.stop.store(true, Ordering::Relaxed);
        if let Some(p) = self.turn.as_mut().and_then(|t| t.pending.take()) {
            self.close_ask(&p, Answer::Refuse);
            self.refuse(&p.id, "stopped");
        }
        let chat = self.turn.as_ref().map_or(self.current, |t| t.chat);
        self.push(
            chat,
            Entry::Note {
                text: "stopped".into(),
                problem: false,
            },
        );
        // the brain is not waited for: a request under way may take long
        self.turn = None;
        true
    }

    fn end(&mut self, problem: Option<String>) {
        let Some(mut t) = self.turn.take() else {
            return;
        };
        if let Some(m) = problem {
            self.push(
                t.chat,
                Entry::Note {
                    text: m,
                    problem: true,
                },
            );
        }
        // The thread sent its last event; it returns the brain at once.
        if let Some(h) = t.handle.take()
            && let Ok(b) = h.join()
        {
            self.idle = Some((t.provider, t.chat, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::{ScriptBrain, Step};

    /// A host with two tools that records the calls it ran.
    #[derive(Default)]
    struct Host {
        home: Option<std::path::PathBuf>,
        ran: Vec<(String, Value)>,
    }

    impl ToolHost for Host {
        fn tools(&self) -> Vec<ToolInfo> {
            vec![
                ToolInfo {
                    name: "view.fit".into(),
                    description: "Fit the view".into(),
                    schema: json!({"type": "object"}),
                    ..Default::default()
                },
                ToolInfo {
                    name: "mesh.close".into(),
                    kind: Some(Kind::Overwrite),
                    ..Default::default()
                },
                ToolInfo {
                    name: "export.image".into(),
                    writes: vec!["path".into()],
                    ..Default::default()
                },
            ]
        }
        fn roots(&self) -> Roots {
            Roots {
                home: self.home.clone(),
                ..Default::default()
            }
        }
        fn call(&mut self, tool: &str, input: Value) -> Outcome {
            self.ran.push((tool.into(), input.clone()));
            Outcome {
                ok: true,
                result: json!({"status": "finished", "tool": tool}),
                summary: format!("{tool} done"),
                step: Some(self.ran.len()),
                ..Default::default()
            }
        }
    }

    fn script(turns: Vec<Vec<Step>>) -> Box<dyn Brain> {
        Box::new(ScriptBrain::new(turns))
    }

    /// Invariant: on the command line a turn waits for its answer, runs
    /// a look call at once, refuses a call that would ask (nobody can
    /// answer) and one outside the project, tells the brain why, and the
    /// chat keeps the order of text and calls. Breaks when a question
    /// hangs a headless turn or a refused call runs anyway.
    #[test]
    fn a_headless_turn_runs_looks_and_refuses_questions() {
        let mut c = Conversation::default();
        let mut h = Host::default();
        let brain = script(vec![vec![
            Step::Say("Fitting. ".into()),
            Step::Call("view.fit".into(), json!({})),
            Step::Call("mesh.close".into(), json!({})),
            Step::Call("export.image".into(), json!({"path": "a.png"})),
            Step::Call("no.such".into(), json!({})),
            Step::Say("Done.".into()),
        ]]);
        c.send("fit it", "script", brain, &mut h).unwrap();
        assert!(!c.busy());
        assert_eq!(h.ran.len(), 1, "{:?}", h.ran);
        let chat = c.chat().unwrap();
        assert_eq!(chat.title, "fit it");
        let states: Vec<_> = chat
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Call { tool, state, .. } => Some((tool.as_str(), *state)),
                _ => None,
            })
            .collect();
        assert_eq!(
            states,
            [
                ("view.fit", CallState::Finished),
                ("mesh.close", CallState::Refused),
                ("export.image", CallState::Refused),
                ("no.such", CallState::Failed),
            ]
        );
        assert!(matches!(&chat.entries[1], Entry::Assistant { text } if text == "Fitting. "));
        assert!(matches!(chat.entries.last(), Some(Entry::Assistant { text }) if text == "Done."));
        assert_eq!(chat.tokens_in, 10);
        // the next turn's history has the calls with their results
        let hist = Conversation::history(chat);
        assert!(hist.iter().any(|m| matches!(m, Message::Result { is_error: true, content, .. } if content.contains("nobody can answer"))));
    }

    /// Invariant: in the window a question waits for your answer while
    /// the brain waits; "once" runs the call and the brain goes on,
    /// "always" also allows the kind and writes murmel-agents.toml, and
    /// Stop ends a turn with its waiting call refused. Breaks when an
    /// answer runs the wrong call, the rule is not kept, or Stop leaves
    /// the turn running.
    #[test]
    fn questions_wait_for_your_answer() {
        let home = std::env::temp_dir().join(format!("murmel-chat-ask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let mut c = Conversation {
            background: true,
            ..Default::default()
        };
        let mut h = Host {
            home: Some(home.clone()),
            ..Default::default()
        };
        let step = || Step::Call("mesh.close".into(), json!({}));
        let brain = script(vec![
            vec![step(), Step::Say("closed".into())],
            vec![step(), step(), Step::Say("twice".into())],
            vec![
                Step::Call("export.image".into(), json!({"path": "x.png"})),
                step(),
            ],
        ]);
        c.send("close", "script", brain, &mut h).unwrap();
        let wait = |c: &mut Conversation, h: &mut Host| {
            for _ in 0..2000 {
                c.pump(h);
                if c.waiting().is_some() || !c.busy() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("no question and no end");
        };
        wait(&mut c, &mut h);
        let (id, tool, kind) = c
            .waiting()
            .map(|(i, t, k)| (i.to_string(), t.to_string(), k))
            .unwrap();
        assert_eq!((tool.as_str(), kind), ("mesh.close", Kind::Overwrite));
        assert!(c.answer("nope", Answer::Once, &mut h).is_err());
        assert!(h.ran.is_empty());
        c.answer(&id, Answer::Once, &mut h).unwrap();
        wait(&mut c, &mut h);
        assert!(!c.busy());
        assert_eq!(h.ran.len(), 1);

        // always: the second call of the kind runs without a question
        let b = c.take_brain("script").unwrap();
        c.send("again", "script", b, &mut h).unwrap();
        wait(&mut c, &mut h);
        let id = c.waiting().unwrap().0.to_string();
        c.answer(&id, Answer::Always, &mut h).unwrap();
        wait(&mut c, &mut h);
        assert!(!c.busy(), "the second call asked again");
        assert_eq!(h.ran.len(), 3);
        assert_eq!(
            Rules::read(&home).unwrap().rule(Kind::Overwrite),
            Rule::Allow
        );

        // stop while a write... runs (allowed), then nothing waits; a new
        // question is refused by Stop
        c.rules.kinds.insert(Kind::Write, Rule::Ask);
        let b = c.take_brain("script").unwrap();
        c.send("stop me", "script", b, &mut h).unwrap();
        wait(&mut c, &mut h);
        assert!(c.waiting().is_some());
        assert!(c.stop());
        assert!(!c.busy());
        let chat = c.chat().unwrap();
        assert!(matches!(chat.entries.last(), Some(Entry::Note { text, .. }) if text == "stopped"));
        assert!(chat.entries.iter().any(|e| matches!(e, Entry::Call { state: CallState::Refused, tool, .. } if tool == "export.image")));
        assert_eq!(h.ran.len(), 3);
    }

    /// Invariant: a brain that fails ends the turn with a problem note
    /// and the chat can go on. Breaks when a failure leaves the turn busy.
    #[test]
    fn a_failing_brain_leaves_a_note() {
        let mut c = Conversation::default();
        let mut h = Host::default();
        c.send(
            "x",
            "script",
            script(vec![vec![Step::Fail("no connection".into())]]),
            &mut h,
        )
        .unwrap();
        assert!(!c.busy());
        assert!(
            matches!(c.chat().unwrap().entries.last(), Some(Entry::Note { problem: true, text }) if text == "no connection")
        );
        assert!(c.send("y", "script", script(vec![]), &mut h).is_ok());
    }

    /// Invariant: dollars add up in the chat, a turn that passes the cap
    /// stops with a note, and the chat then takes no more turns. Breaks
    /// when a cap is ignored and a costly loop runs on.
    #[test]
    fn the_cost_cap_stops_a_chat() {
        let mut c = Conversation {
            cost_cap_usd: 0.05,
            ..Default::default()
        };
        let mut h = Host::default();
        c.send(
            "a",
            "script",
            script(vec![vec![Step::Cost(0.02), Step::Say("one".into())]]),
            &mut h,
        )
        .unwrap();
        c.pump(&mut h);
        assert!((c.chat().unwrap().cost_usd - 0.02).abs() < 1e-9);
        c.send(
            "b",
            "script",
            script(vec![vec![
                Step::Cost(0.04),
                Step::Say("two".into()),
                Step::Cost(0.04),
            ]]),
            &mut h,
        )
        .unwrap();
        c.pump(&mut h);
        let chat = c.chat().unwrap();
        assert!(chat.entries.iter().any(
            |e| matches!(e, Entry::Note { problem: true, text } if text.contains("cost cap"))
        ));
        assert!(!c.busy());
        let e = c.send("c", "script", script(vec![]), &mut h).unwrap_err();
        assert!(e.contains("cap"), "{e}");
        c.new_chat();
        assert!(c.send("d", "script", script(vec![vec![]]), &mut h).is_ok());
    }

    /// A host whose `kofl.build` runs elsewhere: it reports progress,
    /// then its outcome after a moment.
    struct Later {
        asked: Vec<bool>,
    }

    impl ToolHost for Later {
        fn tools(&self) -> Vec<ToolInfo> {
            vec![ToolInfo {
                name: "kofl.build".into(),
                kind: Some(Kind::Long),
                ..Default::default()
            }]
        }
        fn roots(&self) -> Roots {
            Roots::default()
        }
        fn call(&mut self, _tool: &str, _input: Value) -> Outcome {
            panic!("a deferred call must not run here");
        }
        fn call_later(&mut self, _tool: &str, _input: &Value, asked: bool) -> Option<Deferred> {
            self.asked.push(asked);
            let (tx, rx) = mpsc::channel();
            let progress = Arc::new(std::sync::Mutex::new(String::new()));
            let p = progress.clone();
            std::thread::spawn(move || {
                if let Ok(mut s) = p.lock() {
                    *s = "half done".into();
                }
                std::thread::sleep(Duration::from_millis(30));
                let _ = tx.send(Outcome {
                    ok: true,
                    result: json!({"cells": 1000}),
                    summary: "built".into(),
                    ..Default::default()
                });
            });
            Some(Deferred {
                outcome: rx,
                progress,
            })
        }
    }

    /// Invariant: a call that runs elsewhere leaves the turn waiting with
    /// a running row (its progress shown) and answers the brain when its
    /// outcome comes, in a window (pumped each frame) as on the command
    /// line; a long job you allowed on its card says so to the host.
    /// Breaks if a deferred call blocks the pump, is lost, or never
    /// finishes its row.
    #[test]
    fn deferred_calls_finish_later() {
        let mut c = Conversation {
            background: true,
            ..Default::default()
        };
        let mut h = Later { asked: Vec::new() };
        c.send(
            "build",
            "script",
            script(vec![vec![
                Step::Call("kofl.build".into(), json!({})),
                Step::Say("done".into()),
            ]]),
            &mut h,
        )
        .unwrap();
        let start = Instant::now();
        let mut saw_running = false;
        while c.busy() && start.elapsed() < Duration::from_secs(5) {
            c.pump(&mut h);
            if let Some((id, _, _)) = c.waiting() {
                let id = id.to_string();
                c.answer(&id, Answer::Once, &mut h).unwrap();
            }
            saw_running |= c.chat().unwrap().entries.iter().any(|e| {
                matches!(
                    e,
                    Entry::Call {
                        state: CallState::Running,
                        ..
                    }
                )
            });
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(saw_running);
        assert_eq!(h.asked, [true]);
        let chat = c.chat().unwrap();
        assert!(chat.entries.iter().any(|e| matches!(
            e,
            Entry::Call { state: CallState::Finished, summary, .. } if summary == "built"
        )));
        assert!(matches!(chat.entries.last(), Some(Entry::Assistant { text }) if text == "done"));
    }
}
