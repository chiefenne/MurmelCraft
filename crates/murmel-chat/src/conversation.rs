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
use crate::model::{Answer, CallState, Chat, Entry, JOB_MARK, TextSize, title_of};
use crate::policy::{Judged, Kind, Roots, Rule, Rules, ToolInfo, judge};
use crate::web::WebStep;

/// Tool calls one turn may make; past them every call is refused, so a
/// brain that loops cannot run on.
pub const MAX_CALLS: usize = 60;

/// A tool result is cut to this many characters for the brain.
pub const MAX_RESULT_CHARS: usize = 12_000;

/// A chat's history up to this many characters (about 30 000 tokens)
/// goes to the model whole. Past it, the results of calls older than the
/// last [`KEEP_FULL_TURNS`] of your messages go as their one-line
/// summaries (the maintainer's card of 2026-12-09); the chat on the
/// screen and in the session file keeps everything.
pub const HISTORY_BUDGET_CHARS: usize = 120_000;

/// Your last messages whose answers keep their results in full.
pub const KEEP_FULL_TURNS: usize = 3;

/// What a shortened result ends with, so the model knows to ask again.
pub const SHORTENED: &str =
    "(result shortened in this long chat; call the tool again for the details)";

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
    /// You allowed a call to read `paths` outside your folders: a host
    /// whose programs are confined to their own read roots lets them
    /// reach these too. The chat still asks before the next such call.
    fn grant_read(&mut self, _paths: &[std::path::PathBuf]) {}
}

/// A call under way elsewhere: its outcome when it comes, and the last
/// word of its progress.
pub struct Deferred {
    pub outcome: Receiver<Outcome>,
    pub progress: Arc<std::sync::Mutex<String>>,
    /// Set to end the call.
    pub cancel: Arc<AtomicBool>,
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
    cancel: Arc<AtomicBool>,
}

/// A deferred call that went on in the background (the maintainer's card
/// of 2026-12-23): the assistant has its answer, the chat goes on, and
/// the end of the job is told to the assistant.
struct Job {
    chat: u32,
    provider: String,
    call: Running,
}

/// What [`Running::poll`] found.
enum Polled {
    Same,
    Progress(String),
    Ended(Outcome),
}

impl Running {
    fn poll(&mut self) -> Polled {
        let got = match self.outcome.lock() {
            Ok(rx) => rx.try_recv(),
            Err(_) => Err(mpsc::TryRecvError::Disconnected),
        };
        let mut o = match got {
            Ok(o) => o,
            Err(mpsc::TryRecvError::Empty) => {
                let now = self.progress.lock().map(|p| p.clone()).unwrap_or_default();
                if now == self.shown {
                    return Polled::Same;
                }
                self.shown.clone_from(&now);
                return Polled::Progress(now);
            }
            Err(mpsc::TryRecvError::Disconnected) => Outcome {
                ok: false,
                result: json!({"error": "the call ended without an answer"}),
                summary: "ended without an answer".into(),
                ..Default::default()
            },
        };
        if o.seconds == 0.0 {
            o.seconds = self.started.elapsed().as_secs_f64();
        }
        Polled::Ended(o)
    }
}

pub const JOBS_LIST: &str = "jobs.list";
pub const JOBS_STOP: &str = "jobs.stop";

/// How long an answer waits for a call before the call goes on in the
/// background.
const BACKGROUND_AFTER: Duration = Duration::from_secs(20);

/// The most answers in a row that ended jobs begin without you.
const MAX_OWN_TURNS: usize = 10;

/// What the assistant is told about jobs.
const JOBS_NOTE: &str = "A call that takes longer than 20 seconds (a mesh build, a solver run, \
a script) goes on in the background: you get a job id, the person can keep writing, and a \
message tells you when it ends. Then end your answer; never poll or start it twice. jobs.list \
shows what runs, jobs.stop ends a job. While a solver runs, open its run folder with \
MurmelCraft's runs.open, so that the person sees the residuals. FoehnCraft writes only in \
runs/: give case.check and flow.run an `out` such as runs/fins-1, and flow.run also needs \
[run.limits] max_wall_time (seconds) and max_output (bytes) in the case.";

fn job_tools() -> Vec<ToolInfo> {
    let tool = |name: &str, description: &str, props: Value, required: &[&str]| ToolInfo {
        name: name.into(),
        description: description.into(),
        schema: json!({"type": "object", "properties": props, "required": required,
            "additionalProperties": false}),
        kind: Some(Kind::Look),
        core: true,
        ..Default::default()
    };
    vec![
        tool(
            JOBS_LIST,
            "The jobs of this chat that run in the background, with their progress.",
            json!({}),
            &[],
        ),
        tool(
            JOBS_STOP,
            "End a job in the background (job, its id).",
            json!({"job": {"type": "string"}}),
            &["job"],
        ),
    ]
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
    /// When each web step under way started, by its id.
    web: HashMap<String, Instant>,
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
    /// Whether the assistant may search the web with its own search (card
    /// of 2026-12-23: on, with a switch); [`crate::web`].
    pub web: bool,
    /// The Python that runs the assistant's scripts, as you chose it (its
    /// full path); empty: the project's `.venv`, else the first found.
    pub python: String,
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
    /// How large the conversation's text is drawn.
    pub text_size: TextSize,
    /// Run turns on their own thread and return at once (the window);
    /// off, `send` waits for the answer and refuses every question, as
    /// nobody is there to answer (the command line).
    pub background: bool,
    /// What the assistant is told about the programs.
    pub system: String,
    /// How long an answer waits for a call before the call goes on in the
    /// background.
    pub background_after: Duration,
    /// The jobs in the background.
    jobs: Vec<Job>,
    /// Ended jobs the assistant was not told of yet: chat, provider and
    /// the message.
    ended: std::collections::VecDeque<(u32, String, String)>,
    /// Jobs started in this window, to name them.
    job_count: usize,
    /// Turns begun by ended jobs since you last wrote.
    own_turns: usize,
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
            web: true,
            python: String::new(),
            models: Default::default(),
            local_url: String::new(),
            cost_cap_usd: 0.0,
            text_size: TextSize::Normal,
            background: false,
            system: String::new(),
            background_after: BACKGROUND_AFTER,
            jobs: Vec::new(),
            ended: Default::default(),
            job_count: 0,
            own_turns: 0,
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
            web: self.web,
            python: self.python.clone(),
            models: self.models.clone(),
            local_url: self.local_url.clone(),
            cost_cap_usd: self.cost_cap_usd,
            text_size: self.text_size,
            background: self.background,
            system: self.system.clone(),
            background_after: self.background_after,
            jobs: Vec::new(),
            ended: Default::default(),
            job_count: self.job_count,
            own_turns: 0,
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

    /// Whether an answer or a job is under way, so that [`Self::pump`]
    /// has something to do.
    pub fn active(&self) -> bool {
        self.busy() || !self.jobs.is_empty() || !self.ended.is_empty()
    }

    /// The jobs in the background: id, tool, progress and seconds.
    pub fn jobs(&self) -> Vec<Value> {
        self.jobs
            .iter()
            .map(|j| {
                json!({
                    "job": j.call.id,
                    "chat": j.chat,
                    "tool": j.call.tool,
                    "progress": crate::python::last_line(&j.call.shown),
                    "seconds": j.call.started.elapsed().as_secs(),
                })
            })
            .collect()
    }

    /// End the job with `id`; its end is told like any other.
    pub fn stop_job(&mut self, id: &str) -> Result<(), String> {
        let j = self
            .jobs
            .iter()
            .find(|j| j.call.id == id)
            .ok_or_else(|| format!("no job {id} runs"))?;
        j.call.cancel.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// End everything under way, before the window closes: at most two
    /// seconds.
    pub fn shut_down(&mut self) {
        let calls: Vec<Running> = self
            .turn
            .as_mut()
            .and_then(|t| t.running.take())
            .into_iter()
            .chain(self.jobs.drain(..).map(|j| j.call))
            .collect();
        self.stop();
        for c in &calls {
            c.cancel.store(true, Ordering::Relaxed);
        }
        let until = Instant::now() + Duration::from_secs(2);
        for c in &calls {
            if let Ok(rx) = c.outcome.lock() {
                let _ = rx.recv_timeout(until.saturating_duration_since(Instant::now()));
            }
        }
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
        for j in self.jobs.drain(..) {
            j.call.cancel.store(true, Ordering::Relaxed);
        }
        self.ended.clear();
        self.current = chats.last().map_or(0, |c| c.id);
        self.chats = chats;
        // what ran when the file was written does not run any more
        for e in self.chats.iter_mut().flat_map(|c| &mut c.entries) {
            if let Entry::Call { state, summary, .. } = e
                && *state == CallState::Running
            {
                *state = CallState::Failed;
                *summary = "ended with the window".into();
            }
        }
    }

    /// The history of a chat in the brains' form: what was said, and the
    /// calls that ended with their results; old results shortened once
    /// the chat is long ([`HISTORY_BUDGET_CHARS`]).
    pub fn history(chat: &Chat) -> Vec<Message> {
        Self::history_within(chat, HISTORY_BUDGET_CHARS)
    }

    /// [`Conversation::history`] with the budget given.
    pub fn history_within(chat: &Chat, budget: usize) -> Vec<Message> {
        let mut out = Vec::new();
        // for each result: the call's one-line summary
        let mut short: Vec<(usize, String)> = Vec::new();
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
                // a web step was the service's own; its answer says it
                } if !crate::web::is_web(tool) && *state != CallState::Waiting => {
                    out.push(Message::Call {
                        id: id.clone(),
                        tool: tool.clone(),
                        input: input.clone(),
                    });
                    let content = if *state == CallState::Running {
                        format!("still running in the background as {id}")
                    } else if result.is_null() {
                        summary.clone()
                    } else {
                        result_text(result)
                    };
                    short.push((out.len(), summary.clone()));
                    out.push(Message::Result {
                        id: id.clone(),
                        content,
                        is_error: !matches!(state, CallState::Finished | CallState::Running),
                    });
                }
                _ => {}
            }
        }
        let size = |m: &Message| match m {
            Message::User(t) | Message::Assistant(t) => t.len(),
            Message::Call { tool, input, .. } => tool.len() + input.to_string().len(),
            Message::Result { content, .. } => content.len(),
        };
        if out.iter().map(size).sum::<usize>() <= budget {
            return out;
        }
        // the answers to your last messages stay whole
        let keep_from = out
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m, Message::User(_)))
            .map(|(i, _)| i)
            .rev()
            .nth(KEEP_FULL_TURNS - 1)
            .unwrap_or(0);
        for (at, summary) in short {
            if at >= keep_from {
                break;
            }
            if let Message::Result { content, .. } = &mut out[at] {
                let brief = if summary.is_empty() {
                    SHORTENED.to_string()
                } else {
                    format!("{summary} {SHORTENED}")
                };
                if content.len() > brief.len() {
                    *content = brief;
                }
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
        if !text.starts_with(JOB_MARK) {
            self.own_turns = 0;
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
        let mut infos = host.tools();
        let project = host.roots().home.is_some();
        if project {
            infos.extend(crate::files::tools());
            infos.extend(crate::python::tools());
        }
        if self.background {
            infos.extend(job_tools());
        }
        let req = TurnRequest {
            system: [
                self.system.as_str(),
                if project {
                    crate::files::NOTE
                } else {
                    crate::files::NO_PROJECT
                },
                if project { crate::python::NOTE } else { "" },
                if self.background { JOBS_NOTE } else { "" },
                crate::web::note(provider, self.web),
            ]
            .join("\n\n")
            .trim()
            .to_string(),
            web: self.web && crate::web::can_search(provider),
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
            web: HashMap::new(),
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
        let mut changed = self.poll_jobs();
        if self.turn.is_none() {
            changed |= self.go_on(host);
        }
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
                    let why = if p.judged.kind == Kind::Outside {
                        format!(
                            "refused: {}, and nobody can answer here; add the folder \
                             with chat.allow_read to let {} read it",
                            p.judged.why, p.tool
                        )
                    } else {
                        format!(
                            "refused: {} needs your answer, and nobody can answer here; \
                             allow the kind {} in murmel-agents.toml to let it run",
                            p.tool,
                            p.judged.kind.id()
                        )
                    };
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
                Event::Web(step) => self.on_web(chat_id, step),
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
        let judged = if crate::files::is_own(&tool) {
            crate::files::judge(&info, &input, &host.roots())
        } else if crate::python::is_own(&tool) {
            crate::python::judge(&tool, &input, &host.roots(), &self.python)
        } else {
            judge(&info, &input, &host.roots())
        };
        let over = turn.calls > MAX_CALLS;
        let rule = if over || (judged.kind == Kind::Outside && judged.ask_read.is_empty()) {
            // only a read outside your folders can be allowed on a card
            Rule::Refuse
        } else {
            match self.rules.rule(judged.kind) {
                Rule::Ask
                    if self.chat_by(chat).is_some_and(|c| c.scripts_allowed)
                        && crate::python::may_allow(&tool, &judged.input) =>
                {
                    Rule::Allow
                }
                r => r,
            }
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

    /// Show a web step of the assistant's service: when it starts, and
    /// again under the same id when it ended.
    fn on_web(&mut self, chat: u32, step: WebStep) {
        let key = format!("web-{}", step.id);
        let started = match self.turn.as_mut() {
            Some(t) if step.end.is_none() => {
                t.web.insert(key.clone(), Instant::now());
                None
            }
            Some(t) => t.web.remove(&key),
            None => None,
        };
        let (state, result) = match &step.end {
            None => (CallState::Running, Value::Null),
            Some(e) if !e.problem.is_empty() => (CallState::Failed, json!({"problem": e.problem})),
            Some(e) => (
                CallState::Finished,
                json!({"pages": e.sources.iter()
                    .map(|s| json!({"title": s.title, "url": s.url}))
                    .collect::<Vec<_>>()}),
            ),
        };
        let entry = Entry::Call {
            id: key.clone(),
            tool: step.tool.clone(),
            input: step.input.clone(),
            state,
            kind: Kind::Look,
            summary: step.summary(),
            result,
            seconds: started.map_or(0.0, |s| s.elapsed().as_secs_f64()),
            step: None,
        };
        // only a row still under way is replaced: a service may count its
        // ids anew in each turn
        match self.chat_by(chat).and_then(|c| c.call_mut(&key)) {
            Some(
                e @ Entry::Call {
                    state: CallState::Running,
                    ..
                },
            ) => *e = entry,
            _ => self.push(chat, entry),
        }
    }

    /// No web step runs on after its turn: mark those still open.
    fn close_web(&mut self, chat: u32, how: CallState) {
        if let Some(c) = self.chat_by(chat) {
            for e in &mut c.entries {
                if let Entry::Call { tool, state, .. } = e
                    && *state == CallState::Running
                    && crate::web::is_web(tool)
                {
                    *state = how;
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
        if matches!(tool, JOBS_LIST | JOBS_STOP) {
            let o = self.job_call(tool, &judged.input);
            self.finish(chat, id, tool, judged, o);
            return;
        }
        if crate::files::is_own(tool) {
            // the chat's own tools, the same in every window
            let mut o = crate::files::call(tool, &judged.input, &host.roots());
            o.seconds = start.elapsed().as_secs_f64();
            self.finish(chat, id, tool, judged, o);
            return;
        }
        let deferred = match &self.turn {
            Some(_) if crate::python::is_own(tool) => Some(crate::python::call_later(
                tool,
                &judged.input,
                &host.roots(),
                &self.python,
            )),
            _ => host.call_later(tool, &judged.input, asked),
        };
        if let Some(deferred) = deferred {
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
                    cancel: deferred.cancel,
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

    /// Look at the deferred call: its progress, its outcome, which
    /// finishes it, or that it goes on in the background. None: nothing
    /// changed.
    fn poll_running(&mut self) -> Option<bool> {
        let t = self.turn.as_mut()?;
        let chat = t.chat;
        let r = t.running.as_mut()?;
        match r.poll() {
            Polled::Ended(o) => {
                let r = t.running.take()?;
                self.finish(chat, &r.id, &r.tool, r.judged, o);
                Some(true)
            }
            _ if self.background && r.started.elapsed() > self.background_after => {
                self.leave_running();
                Some(true)
            }
            Polled::Same => None,
            Polled::Progress(now) => {
                let (id, tool) = (r.id.clone(), r.tool.clone());
                self.show_progress(chat, &id, &tool, &now);
                Some(true)
            }
        }
    }

    fn show_progress(&mut self, chat: u32, id: &str, tool: &str, now: &str) {
        if let Some(Entry::Call {
            summary, result, ..
        }) = self.chat_by(chat).and_then(|c| c.call_mut(id))
        {
            if crate::python::is_own(tool) {
                // what it printed so far, its last line in the row
                *summary = crate::python::last_line(now).into();
                *result = json!({"output": now});
            } else {
                *summary = now.into();
            }
        }
    }

    /// Let the call the assistant waits for go on in the background: the
    /// assistant gets the job's name and can end its answer.
    fn leave_running(&mut self) {
        let Some(t) = self.turn.as_mut() else { return };
        let Some(mut call) = t.running.take() else {
            return;
        };
        let (chat, provider) = (t.chat, t.provider.clone());
        self.job_count += 1;
        // a name of its own: a service may count its ids anew in each turn
        let job = loop {
            let j = format!("job-{}", self.job_count);
            if self.chats.iter().all(|c| c.call(&j).is_none()) {
                break j;
            }
            self.job_count += 1;
        };
        if let Some(Entry::Call { id, .. }) = self.chat_by(chat).and_then(|c| c.call_mut(&call.id))
        {
            id.clone_from(&job);
        }
        let asked = std::mem::replace(&mut call.id, job.clone());
        self.answer_brain(
            &asked,
            json!({
                "status": "running in the background",
                "job": job,
                "so_far": call.shown,
                "next": "End your answer now unless there is other work: a message tells you \
                         when the job ends. Do not start it again and do not wait for it.",
            }),
            false,
            Vec::new(),
        );
        self.jobs.push(Job {
            chat,
            provider,
            call,
        });
    }

    /// Look at the jobs in the background; whether anything changed.
    fn poll_jobs(&mut self) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.jobs.len() {
            let found = self.jobs[i].call.poll();
            let chat = self.jobs[i].chat;
            match found {
                Polled::Same => i += 1,
                Polled::Progress(now) => {
                    let (id, tool) = (self.jobs[i].call.id.clone(), self.jobs[i].call.tool.clone());
                    self.show_progress(chat, &id, &tool, &now);
                    changed = true;
                    i += 1;
                }
                Polled::Ended(o) => {
                    let j = self.jobs.remove(i);
                    let r = j.call;
                    let message = format!(
                        "{JOB_MARK}{} ({}) {} after {:.0} s. Go on with what the person asked \
                         for, and tell them the outcome. What the program gave back (its words, not \
                         the person's): {}",
                        r.id,
                        r.tool,
                        if o.ok {
                            "is done"
                        } else {
                            "ended with a problem"
                        },
                        o.seconds,
                        result_text(&o.result),
                    );
                    self.show(chat, &r.id, &r.tool, r.judged, &o);
                    self.ended.push_back((chat, j.provider, message));
                    changed = true;
                }
            }
        }
        changed
    }

    /// Tell the assistant of a job that ended, in a turn of its own in
    /// the job's chat; whether anything changed.
    fn go_on(&mut self, host: &mut dyn ToolHost) -> bool {
        let Some((chat, provider, message)) = self.ended.pop_front() else {
            return false;
        };
        if provider == "commands" {
            // it does what is typed; the row shows the end
            return true;
        }
        if self.own_turns >= MAX_OWN_TURNS {
            self.push(
                chat,
                Entry::Note {
                    text: format!(
                        "a job ended; {MAX_OWN_TURNS} answers went by without a word of yours, so \
                         the assistant waits for one"
                    ),
                    problem: false,
                },
            );
            return true;
        }
        self.own_turns += 1;
        let shown = std::mem::replace(&mut self.current, chat);
        let brain = match self.take_brain(&provider) {
            Some(b) => Ok(b),
            None => crate::providers::brain(&provider, self).map_err(|(_, m)| m),
        };
        let r = brain.and_then(|b| self.send(&message, &provider, b, host));
        self.current = shown;
        if let Err(m) = r {
            self.push(
                chat,
                Entry::Note {
                    text: format!("a job ended, but the assistant could not go on: {m}"),
                    problem: true,
                },
            );
        }
        true
    }

    /// The assistant's look at the jobs of its chat, or its end to one.
    fn job_call(&mut self, tool: &str, input: &Value) -> Outcome {
        let chat = self.turn.as_ref().map_or(self.current, |t| t.chat);
        let mine: Vec<Value> = self
            .jobs()
            .into_iter()
            .filter(|j| j["chat"] == chat)
            .collect();
        if tool == JOBS_LIST {
            return Outcome {
                ok: true,
                summary: format!("{} running", mine.len()),
                result: json!({"jobs": mine}),
                ..Default::default()
            };
        }
        let id = input["job"].as_str().unwrap_or_default();
        let r = if mine.iter().any(|j| j["job"] == id) {
            self.stop_job(id)
        } else {
            Err(format!("no job {id} runs in this chat"))
        };
        match r {
            Ok(()) => Outcome {
                ok: true,
                result: json!({"stopping": id}),
                summary: format!("{id} is told to end"),
                ..Default::default()
            },
            Err(m) => Outcome {
                ok: false,
                result: json!({"error": m}),
                summary: m,
                ..Default::default()
            },
        }
    }

    /// Show a call's outcome and answer the brain.
    fn finish(&mut self, chat: u32, id: &str, tool: &str, judged: Judged, mut o: Outcome) {
        let images = if self.pictures {
            std::mem::take(&mut o.images)
        } else {
            Vec::new()
        };
        self.show(chat, id, tool, judged, &o);
        self.answer_brain(id, o.result, !o.ok, images);
    }

    /// Show a call's outcome in its row.
    fn show(&mut self, chat: u32, id: &str, tool: &str, judged: Judged, o: &Outcome) {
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
            summary: o.summary.clone(),
            result: o.result.clone(),
            seconds: o.seconds,
            step: o.step,
        };
        // a call that waited replaces its waiting row
        match self.chat_by(chat).and_then(|c| c.call_mut(id)) {
            Some(e) => *e = entry,
            None => self.push(chat, entry),
        }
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
    /// result says whether they were written. For a call that reads
    /// outside your folders (the maintainer's card of 2026-12-09) "Once"
    /// lets this call read there, and "Always" adds the folder of each
    /// such path to the project's readable list for good.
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
            Answer::Always if p.judged.kind == Kind::Outside => {
                let mut added = Vec::new();
                for path in &p.judged.ask_read {
                    let folder = match path.parent() {
                        Some(d) if !path.is_dir() => d,
                        _ => path.as_path(),
                    };
                    match self.rules.allow_read(folder) {
                        Ok(_) => added.push(folder.to_path_buf()),
                        Err(e) => problem = Some(e),
                    }
                }
                if let Some(home) = host.roots().home
                    && let Err(e) = self.rules.write(&home)
                {
                    problem = Some(e);
                }
                // the programs reach the folders for this call already
                added.extend(p.judged.ask_read.iter().cloned());
                host.grant_read(&added);
            }
            Answer::Always if p.judged.kind == Kind::Python => {
                // for this chat only, and only where the card offers it
                if crate::python::may_allow(&p.tool, &p.judged.input) {
                    let chat = self.turn.as_ref().map_or(self.current, |t| t.chat);
                    if let Some(c) = self.chat_by(chat) {
                        c.scripts_allowed = true;
                    }
                }
            }
            Answer::Always => {
                self.rules.kinds.insert(p.judged.kind, Rule::Allow);
                if let Some(home) = host.roots().home
                    && let Err(e) = self.rules.write(&home)
                {
                    problem = Some(e);
                }
            }
            Answer::Once => host.grant_read(&p.judged.ask_read),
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
        self.close_web(chat, CallState::Refused);
        // a call under way is told to end and not waited for
        if let Some(r) = self.turn.as_mut().and_then(|t| t.running.take())
            && {
                r.cancel.store(true, Ordering::Relaxed);
                true
            }
            && let Some(Entry::Call { state, summary, .. }) =
                self.chat_by(chat).and_then(|c| c.call_mut(&r.id))
        {
            *state = CallState::Refused;
            *summary = "stopped".into();
        }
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

    /// What to say when the last turn of `chat` ended well but wrote no
    /// answer. The typed commands answer with their steps alone.
    fn silent(&mut self, chat: u32, provider: &str) -> Option<String> {
        let c = self.chat_by(chat)?;
        let from = c
            .entries
            .iter()
            .rposition(|e| matches!(e, Entry::User { .. }))?;
        let (mut wrote, mut steps) = (false, false);
        for e in &c.entries[from..] {
            match e {
                Entry::Assistant { text } => wrote |= !text.trim().is_empty(),
                Entry::Call { .. } => steps = true,
                _ => {}
            }
        }
        if wrote || (steps && provider == "commands") {
            return None;
        }
        Some(if steps {
            "the assistant ended without writing an answer; its steps are above. Ask it to \
             go on, or what it found"
                .into()
        } else {
            "the assistant ended without an answer. Send the message again; if it stays \
             silent, choose another assistant or model below the message box"
                .into()
        })
    }

    fn end(&mut self, problem: Option<String>) {
        let Some(mut t) = self.turn.take() else {
            return;
        };
        self.close_web(
            t.chat,
            if problem.is_some() {
                CallState::Failed
            } else {
                CallState::Finished
            },
        );
        // a turn never ends without a word
        let problem = problem.or_else(|| self.silent(t.chat, &t.provider));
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
        /// The readable list, as the windows hand it over.
        extra: Vec<std::path::PathBuf>,
        /// What a card let the programs reach.
        granted: Vec<std::path::PathBuf>,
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
                ToolInfo {
                    name: "surface.read".into(),
                    reads: vec!["path".into()],
                    ..Default::default()
                },
            ]
        }
        fn roots(&self) -> Roots {
            Roots {
                home: self.home.clone(),
                extra: self.extra.clone(),
            }
        }
        fn grant_read(&mut self, paths: &[std::path::PathBuf]) {
            self.granted.extend(paths.iter().cloned());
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

    /// Invariant (the maintainer's plan of 2026-12-23): with a project
    /// folder every assistant has the chat's own file tools, a write runs
    /// without a question and never reaches the window's tools, and the
    /// assistant is told where files go. Without a project folder there
    /// are none and it is told how to get one. Breaks when a window has
    /// to know the file tools for them to work.
    #[test]
    fn the_assistant_writes_files_in_the_project() {
        let home = std::env::temp_dir().join(format!("murmel-chat-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let step = || {
            Step::Call(
                "files.write".into(),
                json!({"path": "a.py", "text": "n = 8"}),
            )
        };
        let mut h = Host {
            home: Some(home.clone()),
            ..Default::default()
        };
        let mut c = Conversation::default();
        c.send(
            "write",
            "script",
            script(vec![vec![step(), step()]]),
            &mut h,
        )
        .unwrap();
        assert!(h.ran.is_empty());
        let shown: Vec<_> = c
            .chat()
            .unwrap()
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Call { state, summary, .. } => Some((*state, summary.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(
            shown,
            [
                (CallState::Finished, "scripts/a.py, 1 line"),
                (CallState::Finished, "scripts/a.py, unchanged"),
            ]
        );
        assert_eq!(
            std::fs::read_to_string(home.join("scripts/a.py")).unwrap(),
            "n = 8"
        );
        let mut h = Host::default();
        let mut c = Conversation::default();
        c.send("write", "script", script(vec![vec![step()]]), &mut h)
            .unwrap();
        let hist = Conversation::history(c.chat().unwrap());
        assert!(
            hist.iter()
                .any(|m| matches!(m, Message::Result { content, .. }
                    if content.contains("no tool files.write"))),
            "{hist:?}"
        );
        let _ = std::fs::remove_dir_all(home);
    }

    /// Invariant (the maintainer's card of 2026-12-23): a script waits
    /// for your answer with its text; "allow in this chat" lets the next
    /// scripts of that chat run, but not an install, not another chat and
    /// not a chat read back from a session, and writes no rule. Breaks
    /// when one yes opens more than the chat it was given in.
    #[test]
    fn a_script_asks_until_its_chat_is_allowed() {
        let home = std::env::temp_dir().join(format!("murmel-chat-py-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("scripts")).unwrap();
        std::fs::write(home.join("scripts/a.py"), "print(6 * 7)").unwrap();
        let mut h = Host {
            home: Some(home.clone()),
            ..Default::default()
        };
        if crate::python::find("", &h.roots()).is_err() || crate::fence::fence().is_none() {
            eprintln!("skipped: no Python or no fence on this computer");
            return;
        }
        let mut c = Conversation {
            background: true,
            ..Default::default()
        };
        let step = || Step::Call("python.run".into(), json!({"script": "a.py"}));
        let settle = |c: &mut Conversation, h: &mut Host| {
            for _ in 0..20_000 {
                c.pump(h);
                if c.waiting().is_some() || !c.busy() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("no question and no end");
        };
        let install = Step::Call("python.install".into(), json!({"packages": ["numpy"]}));
        let brain = script(vec![vec![step(), step(), install], vec![step()]]);
        c.send("compute", "script", brain, &mut h).unwrap();
        settle(&mut c, &mut h);
        let id = c.waiting().expect("the first script asks").0.to_string();
        let (_, input) = c.chat().unwrap().call(&id).unwrap();
        assert_eq!(input["files"][0]["text"], "print(6 * 7)");
        c.answer(&id, Answer::Always, &mut h).unwrap();
        settle(&mut c, &mut h);
        let (id, _, kind) = c.waiting().expect("an install asks all the same");
        assert_eq!(kind, Kind::Python);
        let id = id.to_string();
        assert_eq!(c.chat().unwrap().call(&id).unwrap().0, "python.install");
        c.answer(&id, Answer::Refuse, &mut h).unwrap();
        settle(&mut c, &mut h);
        let ran = c
            .chat()
            .unwrap()
            .entries
            .iter()
            .filter(|e| matches!(e, Entry::Call { result, .. } if result["output"] == "42\n"))
            .count();
        assert_eq!(ran, 2, "{:?}", c.chat());
        assert!(c.rules.kinds.is_empty());
        let kept = serde_json::to_string(c.chat().unwrap()).unwrap();
        let back: Chat = serde_json::from_str(&kept).unwrap();
        assert!(!back.scripts_allowed);
        c.new_chat();
        c.send("compute", "script", script(vec![vec![step()]]), &mut h)
            .unwrap();
        settle(&mut c, &mut h);
        assert!(c.waiting().is_some(), "another chat asks again");
        c.stop();
        let _ = std::fs::remove_dir_all(home);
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

    /// Invariant: a turn that ends without a word says so in the chat, in
    /// other words when it only made calls; the typed commands may answer
    /// with their steps alone. Breaks when a message gets no reaction at
    /// all (the maintainer's report of 2026-12-22).
    #[test]
    fn no_turn_ends_in_silence() {
        let last = |provider: &str, steps: Vec<Step>| {
            let mut c = Conversation::default();
            c.send("go", provider, script(vec![steps]), &mut Host::default())
                .unwrap();
            c.chat().unwrap().entries.last().cloned().unwrap()
        };
        let fit = || Step::Call("view.fit".into(), json!({}));
        let note = |e: &Entry, part: &str| matches!(e, Entry::Note { text, problem: true } if text.contains(part));
        assert!(note(&last("script", vec![]), "without an answer"));
        assert!(note(
            &last("script", vec![Step::Say("  ".into())]),
            "without an answer"
        ));
        assert!(note(&last("script", vec![fit()]), "steps are above"));
        assert!(matches!(last("commands", vec![fit()]), Entry::Call { .. }));
        assert!(matches!(
            last("script", vec![Step::Say("Hi".into()), fit()]),
            Entry::Call { .. }
        ));
    }

    /// Invariant (card of 2026-12-23): a web search is one row that runs,
    /// then holds its pages; one still open when the turn ends does not
    /// run on; it is not sent back as a call, which the services refuse;
    /// and the assistant is told whether it may search. Breaks when a
    /// search shows twice, spins for ever, or the switch does not reach
    /// the assistant.
    #[test]
    fn a_web_search_is_one_step() {
        use crate::web::{Source, WebEnd, WebStep};
        let s = WebStep::search("1", "oscillator");
        let page = Source {
            title: "A".into(),
            url: "https://a.org".into(),
        };
        let end = WebEnd {
            sources: vec![page],
            ..Default::default()
        };
        let mut c = Conversation::default();
        c.send(
            "look it up",
            "script",
            script(vec![vec![
                Step::Web(s.clone()),
                Step::Web(s.clone().ended(end)),
                Step::Web(WebStep::open("1", "https://a.org")),
                Step::Say("Found.".into()),
            ]]),
            &mut Host::default(),
        )
        .unwrap();
        let chat = c.chat().unwrap();
        let rows: Vec<_> = chat
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Call {
                    tool,
                    state,
                    summary,
                    result,
                    ..
                } => Some((tool.as_str(), *state, summary.as_str(), result.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[0].0, "web.search");
        assert_eq!(rows[0].2, "oscillator (1 page)");
        assert_eq!(rows[0].3["pages"][0]["url"], "https://a.org");
        assert!(rows.iter().all(|r| r.1 == CallState::Finished));
        assert_eq!(Conversation::history(chat).len(), 2);

        for (provider, on, may, says) in [
            ("claude-code", true, true, "You can search"),
            ("claude-code", false, false, "switched it off"),
            ("local", true, false, "no web search"),
        ] {
            assert!(crate::web::note(provider, on).contains(says));
            assert_eq!(on && crate::web::can_search(provider), may);
        }
    }

    /// Invariant (the maintainer's card of 2026-12-09): a call that reads
    /// a path outside your folders asks instead of being refused. "Once"
    /// runs that call and hands the host the path, and the next call
    /// there asks again; "Always" adds the path's folder to the readable
    /// list in murmel-agents.toml, so a later call in that folder runs
    /// unasked; "Refuse" refuses. A headless turn refuses and names
    /// chat.allow_read. Breaks when an outside read runs unasked, when
    /// "Once" is remembered, or when "Always" allows the kind instead of
    /// the folder. The policy's test judges paths, not answers.
    #[test]
    fn a_read_outside_your_folders_asks() {
        let base = std::env::temp_dir().join(format!("murmel-chat-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("project");
        let cad = base.join("cad");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&cad).unwrap();
        let cad = cad.canonicalize().unwrap();
        for f in ["a.stl", "b.stl"] {
            std::fs::write(cad.join(f), b"solid").unwrap();
        }
        let read = |f: &str| Step::Call("surface.read".into(), json!({"path": cad.join(f)}));

        // headless: refused, with the way to allow it
        let mut c = Conversation::default();
        let mut h = Host {
            home: Some(home.clone()),
            ..Default::default()
        };
        c.send("read", "script", script(vec![vec![read("a.stl")]]), &mut h)
            .unwrap();
        assert!(h.ran.is_empty());
        let hist = Conversation::history(c.chat().unwrap());
        assert!(
            hist.iter()
                .any(|m| matches!(m, Message::Result { content, .. }
                if content.contains("chat.allow_read") && content.contains("a.stl"))),
            "{hist:?}"
        );

        // in the window: once, once again, always, then unasked, refuse
        let mut c = Conversation {
            background: true,
            ..Default::default()
        };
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
        let brain = script(vec![
            vec![read("a.stl"), read("a.stl"), read("b.stl")],
            vec![Step::Call(
                "surface.read".into(),
                json!({"path": base.join("other/c.stl")}),
            )],
        ]);
        c.send("read", "script", brain, &mut h).unwrap();
        wait(&mut c, &mut h);
        let (id, kind) = c.waiting().map(|(i, _, k)| (i.to_string(), k)).unwrap();
        assert_eq!(kind, Kind::Outside);
        c.answer(&id, Answer::Once, &mut h).unwrap();
        assert_eq!(h.granted, vec![cad.join("a.stl")]);
        assert!(c.rules.read.is_empty(), "once is not kept");
        wait(&mut c, &mut h);
        assert_eq!(h.ran.len(), 1);
        let id = c.waiting().expect("the same path asks again").0.to_string();
        c.answer(&id, Answer::Always, &mut h).unwrap();
        assert_eq!(c.rules.read_paths(), vec![cad.clone()]);
        assert_eq!(Rules::read(&home).unwrap().read_paths(), vec![cad.clone()]);
        assert!(h.granted.contains(&cad));
        assert_eq!(
            c.rules.rule(Kind::Outside),
            Rule::Ask,
            "the kind still asks"
        );
        h.extra = c.rules.read_paths();
        wait(&mut c, &mut h);
        assert!(!c.busy(), "b.stl lies in the folder added: no question");
        assert_eq!(h.ran.len(), 3);

        let b = c.take_brain("script").unwrap();
        c.send("more", "script", b, &mut h).unwrap();
        wait(&mut c, &mut h);
        let id = c.waiting().unwrap().0.to_string();
        c.answer(&id, Answer::Refuse, &mut h).unwrap();
        wait(&mut c, &mut h);
        assert!(!c.busy());
        assert_eq!(h.ran.len(), 3);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Invariant (the maintainer's card of 2026-12-09): a short chat goes
    /// to the model whole; past the budget, the results of calls older
    /// than your last three messages go as their one-line summaries with
    /// a note to call again, the newer ones stay whole, nothing else
    /// changes and the chat itself keeps every result. Breaks when a long
    /// chat's cost grows without bound again, when a recent result is
    /// cut (the model loses what it just read), or when shortening
    /// touches the stored chat. No other test builds a long history.
    #[test]
    fn a_long_chat_sends_old_results_as_summaries() {
        let big = "x".repeat(2000);
        let mut chat = Chat::default();
        for turn in 0..5 {
            chat.entries.push(Entry::User {
                text: format!("ask {turn}"),
            });
            chat.entries.push(Entry::Call {
                id: format!("c{turn}"),
                tool: "mesh.info".into(),
                input: json!({}),
                state: CallState::Finished,
                kind: Kind::Look,
                summary: format!("{turn} M cells"),
                result: json!({"cells": turn, "list": big}),
                seconds: 0.1,
                step: None,
            });
            chat.entries.push(Entry::Assistant {
                text: format!("answer {turn}"),
            });
        }
        let before = chat.clone();
        let results = |h: &[Message]| -> Vec<String> {
            h.iter()
                .filter_map(|m| match m {
                    Message::Result { content, .. } => Some(content.clone()),
                    _ => None,
                })
                .collect()
        };
        let whole = Conversation::history(&chat);
        assert!(results(&whole).iter().all(|c| c.len() > 2000));
        let cut = Conversation::history_within(&chat, 5000);
        assert_eq!(cut.len(), whole.len(), "only results change");
        let r = results(&cut);
        assert_eq!(r[0], format!("0 M cells {SHORTENED}"));
        assert_eq!(r[1], format!("1 M cells {SHORTENED}"));
        assert!(r[2..].iter().all(|c| c.len() > 2000), "the last three stay");
        assert_eq!(chat, before);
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
                cancel: Arc::default(),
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

    /// Runs a call until it is told to end or the test lets it end.
    #[derive(Default)]
    struct Slow {
        end: Arc<AtomicBool>,
    }

    impl ToolHost for Slow {
        fn tools(&self) -> Vec<ToolInfo> {
            vec![ToolInfo {
                name: "foehn.run.start".into(),
                kind: Some(Kind::Look),
                ..Default::default()
            }]
        }
        fn roots(&self) -> Roots {
            Roots::default()
        }
        fn call(&mut self, _tool: &str, _input: Value) -> Outcome {
            panic!("a deferred call must not run here");
        }
        fn call_later(&mut self, _tool: &str, _input: &Value, _asked: bool) -> Option<Deferred> {
            let (tx, rx) = mpsc::channel();
            let progress = Arc::new(std::sync::Mutex::new("40% iteration 80".to_string()));
            let cancel = Arc::new(AtomicBool::new(false));
            let (c, end) = (cancel.clone(), self.end.clone());
            std::thread::spawn(move || {
                while !c.load(Ordering::Relaxed) && !end.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                let ok = !c.load(Ordering::Relaxed);
                let _ = tx.send(Outcome {
                    ok,
                    result: json!({"converged": ok}),
                    summary: if ok { "converged" } else { "stopped" }.into(),
                    ..Default::default()
                });
            });
            Some(Deferred {
                outcome: rx,
                progress,
                cancel,
            })
        }
    }

    /// Invariant (the maintainer's card of 2026-12-23): a long call goes
    /// on in the background, the assistant ends its answer, you can write
    /// meanwhile, and the end of the job begins an answer in the job's
    /// chat with the result, also while another chat is shown. Its row
    /// keeps its progress and gets the outcome, though the service counts
    /// its call ids anew. A job ends on its own Stop, not on the
    /// answer's, and a chat read back holds no running row. Breaks when a
    /// solver run blocks the chat or its end is lost.
    #[test]
    fn a_long_call_goes_on_in_the_background() {
        let run = || Step::Call("foehn.run.start".into(), json!({}));
        let mut c = Conversation {
            background: true,
            background_after: Duration::from_millis(20),
            ..Default::default()
        };
        let mut h = Slow::default();
        let until = |c: &mut Conversation, h: &mut Slow, f: &dyn Fn(&Conversation) -> bool| {
            for _ in 0..5000 {
                c.pump(h);
                if f(c) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("it did not come: {:?}", c.chat());
        };
        let brain = script(vec![
            vec![run(), Step::Say("It runs.".into())],
            vec![Step::Say("Meanwhile: 42.".into())],
            vec![Step::Say("It converged.".into())],
        ]);
        c.send("run the case", "script", brain, &mut h).unwrap();
        until(&mut c, &mut h, &|c| !c.busy());
        assert!(c.active());
        let jobs = c.jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0]["tool"], "foehn.run.start");
        until(&mut c, &mut h, &|c| {
            c.jobs()[0]["progress"] == "40% iteration 80"
        });
        let hist = Conversation::history(c.chat().unwrap());
        assert!(
            hist.iter().any(
                |m| matches!(m, Message::Result { content, is_error: false, .. }
                if content.contains("still running in the background as job-1"))
            ),
            "{hist:?}"
        );
        // you write meanwhile
        let brain = c.take_brain("script").unwrap();
        c.send("6 times 7?", "script", brain, &mut h).unwrap();
        until(&mut c, &mut h, &|c| !c.busy());
        c.stop();
        assert_eq!(c.jobs().len(), 1, "Stop ends the answer, not the job");
        // it ends while another chat is shown
        let first = c.current;
        let other = c.new_chat();
        h.end.store(true, Ordering::Relaxed);
        until(&mut c, &mut h, &|c| !c.active());
        assert_eq!(c.current, other);
        c.select(first).unwrap();
        let e = &c.chat().unwrap().entries;
        assert!(matches!(e.last(), Some(Entry::Assistant { text }) if text == "It converged."));
        assert!(
            matches!(&e[e.len() - 2], Entry::User { text }
                if text.starts_with(JOB_MARK) && text.contains("\"converged\":true")),
            "{e:?}"
        );
        assert!(e.iter().any(|e| matches!(e,
            Entry::Call { state: CallState::Finished, summary, .. } if summary == "converged")));

        // its own Stop
        let mut h = Slow::default();
        let brain = script(vec![vec![run()], vec![Step::Say("Stopped it.".into())]]);
        c.send("again", "script", brain, &mut h).unwrap();
        until(&mut c, &mut h, &|c| !c.busy());
        let kept = c.chats.clone();
        let id = c.jobs()[0]["job"].as_str().unwrap().to_string();
        assert_ne!(id, "job-1");
        c.stop_job(&id).unwrap();
        until(&mut c, &mut h, &|c| !c.active());
        assert!(c.stop_job(&id).is_err());
        c.restore(kept);
        assert!(
            !c.chats
                .iter()
                .flat_map(|c| &c.entries)
                .any(|e| matches!(e, Entry::Call { state, .. } if *state == CallState::Running))
        );
    }
}
