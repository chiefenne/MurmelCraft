//! A chat with a language model that drives MurmelCraft, KoflCraft and FoehnCraft.
//!
//! This crate holds what every front end shares: the chat model ([`model`]),
//! the rules that decide which tool calls run, ask or are refused ([`policy`]),
//! the interface to a model ([`brain`]) and the conversation that ties them
//! together ([`conversation`]). It has no viewer dependency, so the MurmelCraft
//! window and the small standalone chat window use it alike. The egui panel
//! sits behind the `panel` feature.

pub mod anthropic;
pub mod brain;
pub mod claude_code;
pub mod codex;
pub mod conversation;
pub mod fence;
pub mod files;
pub mod hub;
pub mod keys;
pub mod model;
pub mod openai;
pub mod policy;
pub mod providers;
pub mod python;
pub mod relay;
pub mod responses;
pub mod toolset;
pub mod web;

#[cfg(feature = "panel")]
pub mod panel;

pub use brain::{
    Brain, Event, Link, Message, ScriptBrain, Step, ToolAnswer, ToolSpec, TurnRequest,
};
pub use conversation::{Conversation, Deferred, MAX_CALLS, MAX_RESULT_CHARS, Outcome, ToolHost};
pub use model::{Answer, CallState, Chat, Entry, TextSize, title_of};
pub use policy::{
    Judged, Kind, Place, RULES_FILE, Roots, Rule, Rules, ToolInfo, WRITE_FOLDERS, judge,
};
