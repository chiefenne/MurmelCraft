//! A brain answers one turn of a chat: it reads the conversation and the
//! tools, streams its answer as pieces of text and asks for tool calls,
//! each of which it waits for. The conversation ([`crate::Conversation`])
//! runs the turn on a thread of its own and judges and runs every call;
//! a brain never runs a tool itself.
//!
//! Brains: the scripted one here (tests and the guide's examples), the
//! offline commands brain of MurmelCraft (`murmel_tools::chat`), and the
//! agent apps and model services of later stages.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use serde_json::Value;

use crate::web::WebStep;

/// A tool as a brain sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub schema: Value,
    /// Given to a model at once; the rest through tool search.
    pub core: bool,
}

/// The conversation so far, in a form every provider can take.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    User(String),
    Assistant(String),
    Call {
        id: String,
        tool: String,
        input: Value,
    },
    Result {
        id: String,
        /// The result as text (JSON), shortened when long.
        content: String,
        is_error: bool,
    },
}

/// What a brain gets for a turn.
#[derive(Clone, Debug, Default)]
pub struct TurnRequest {
    pub system: String,
    pub history: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    /// The assistant may use its own web search and page reader (the
    /// switch in Chat settings; [`crate::web`]).
    pub web: bool,
}

/// What a brain sends while it answers.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A piece of the answer (Markdown).
    Text(String),
    /// Call a tool; the brain waits for its answer.
    Call {
        id: String,
        tool: String,
        input: Value,
    },
    /// The assistant used its own web search or read a page; the service
    /// did the work, the chat only shows it. Sent once when it starts and
    /// once, with the same id, when it ended.
    Web(WebStep),
    /// Tokens of this turn's requests, added to the chat's count.
    Usage { input: u64, output: u64 },
    /// What this turn's requests cost in US dollars, as the provider's
    /// list prices count it (services with keys only).
    Cost(f64),
    /// The provider's own id of this conversation (Claude Code's session),
    /// kept in the chat so a later turn, or the session loaded again,
    /// goes on with it.
    Session(String),
    /// The turn is over.
    Done,
    /// The turn ended with a problem (no connection, the app refused).
    Failed(String),
}

/// The answer to a tool call.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolAnswer {
    pub id: String,
    /// The result envelope, or the reason it did not run.
    pub content: Value,
    pub is_error: bool,
    /// Pictures the call made (PNG), for brains that can look at them.
    pub images: Vec<Vec<u8>>,
}

/// A brain's line to the conversation.
pub struct Link {
    events: Sender<Event>,
    answers: Receiver<ToolAnswer>,
    stop: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Link {
    pub fn new(
        events: Sender<Event>,
        answers: Receiver<ToolAnswer>,
        stop: Arc<AtomicBool>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            events,
            answers,
            stop,
            wake,
        }
    }

    fn send(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }

    /// Stream a piece of the answer.
    pub fn say(&self, text: &str) {
        if !text.is_empty() {
            self.send(Event::Text(text.into()));
        }
    }

    pub fn usage(&self, input: u64, output: u64) {
        self.send(Event::Usage { input, output });
    }

    /// Dollars spent on a request.
    pub fn cost(&self, usd: f64) {
        if usd > 0.0 {
            self.send(Event::Cost(usd));
        }
    }

    /// Show a web search or a page read.
    pub fn web(&self, step: WebStep) {
        self.send(Event::Web(step));
    }

    /// The provider's id of this conversation.
    pub fn session(&self, id: &str) {
        self.send(Event::Session(id.into()));
    }

    /// Whether you pressed Stop: a brain checks it between steps and
    /// returns.
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Ask for a tool call and wait for its answer; `None` once the turn
    /// is stopped.
    pub fn call(&self, id: &str, tool: &str, input: Value) -> Option<ToolAnswer> {
        if self.stopped() {
            return None;
        }
        self.send(Event::Call {
            id: id.into(),
            tool: tool.into(),
            input,
        });
        loop {
            match self.answers.recv_timeout(Duration::from_millis(50)) {
                Ok(a) if a.id == id => return Some(a),
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) if !self.stopped() => continue,
                Err(_) => return None,
            }
        }
    }
}

/// Something that answers turns.
pub trait Brain: Send + Sync {
    /// Answer one turn: stream text with [`Link::say`], call tools with
    /// [`Link::call`]. Return when the answer is complete or the turn
    /// was stopped; an error ends the turn with a note.
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String>;
}

/// One step of a scripted turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Say(String),
    Call(String, Value),
    Fail(String),
    /// Report dollars spent.
    Cost(f64),
    /// Show a web search or a page read.
    Web(WebStep),
}

/// A brain that plays a script, one list of steps per turn: for tests
/// and examples. Past the script it says so.
#[derive(Clone, Debug, Default)]
pub struct ScriptBrain {
    pub turns: Vec<Vec<Step>>,
    played: usize,
    /// The requests it was given, for tests.
    pub seen: Vec<TurnRequest>,
    /// Tokens it reports after each turn; `None` reports none (the README
    /// pictures, which must not show a made-up count).
    pub usage: Option<(u64, u64)>,
}

impl ScriptBrain {
    pub fn new(turns: Vec<Vec<Step>>) -> Self {
        Self {
            turns,
            played: 0,
            seen: Vec::new(),
            usage: Some((10, 5)),
        }
    }
}

impl Brain for ScriptBrain {
    fn turn(&mut self, req: TurnRequest, link: &Link) -> Result<(), String> {
        self.seen.push(req);
        let Some(steps) = self.turns.get(self.played).cloned() else {
            link.say("(the script has no more turns)");
            return Ok(());
        };
        self.played += 1;
        for (i, s) in steps.into_iter().enumerate() {
            if link.stopped() {
                return Ok(());
            }
            match s {
                Step::Say(t) => link.say(&t),
                Step::Call(tool, input) => {
                    let id = format!("s{}-{i}", self.played);
                    let a = link.call(&id, &tool, input);
                    if a.is_none() {
                        return Ok(());
                    }
                }
                Step::Fail(m) => return Err(m),
                Step::Cost(usd) => link.cost(usd),
                Step::Web(w) => link.web(w),
            }
        }
        if let Some((input, output)) = self.usage {
            link.usage(input, output);
        }
        Ok(())
    }
}
