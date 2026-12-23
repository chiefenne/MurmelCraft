//! What a chat holds: your lines, the assistant's answers, each tool call
//! with its state and result, the questions it asked you, and notes. This
//! part is kept in a MurmelCraft session file (`chats`) and in the
//! standalone window's chat files; nothing in it is a key or a picture.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::policy::Kind;

/// Where a tool call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    /// Waiting for your answer to its question.
    Waiting,
    Running,
    Finished,
    Failed,
    /// You or the rules refused it; it did not run.
    Refused,
}

/// How large the conversation's text and the message box's are (the
/// maintainer's card of 2026-12-09: a size of the chat's own; the side
/// panel's rows follow the model tree).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl TextSize {
    pub const ALL: [TextSize; 3] = [TextSize::Small, TextSize::Normal, TextSize::Large];

    pub fn id(self) -> &'static str {
        match self {
            TextSize::Small => "small",
            TextSize::Normal => "normal",
            TextSize::Large => "large",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == s)
    }

    /// The factor on the window's text sizes.
    pub fn factor(self) -> f32 {
        match self {
            TextSize::Small => 0.9,
            TextSize::Normal => 1.0,
            TextSize::Large => 1.2,
        }
    }

    pub fn is_normal(&self) -> bool {
        *self == TextSize::Normal
    }
}

/// Your answer to a question of the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Run this call.
    Once,
    /// Run this call and every later one of its kind in this project.
    Always,
    /// Do not run it; the assistant is told so.
    Refuse,
}

impl Answer {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "once" | "allow" => Some(Self::Once),
            "always" => Some(Self::Always),
            "refuse" | "no" => Some(Self::Refuse),
            _ => None,
        }
    }
}

/// One entry of a chat, in the order it happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "entry", rename_all = "snake_case")]
pub enum Entry {
    /// What you typed.
    User { text: String },
    /// What the assistant answered (Markdown).
    Assistant { text: String },
    /// A tool call of the assistant.
    Call {
        /// The assistant's id of the call.
        id: String,
        /// The tool, as the assistant named it (`view.fit`, `kofl.mesh.build`).
        tool: String,
        input: Value,
        state: CallState,
        /// The kind the call was judged to be.
        kind: Kind,
        /// One line on the result or the reason it failed.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        summary: String,
        /// The result as the tool returned it (`null` while it runs).
        #[serde(default, skip_serializing_if = "Value::is_null")]
        result: Value,
        #[serde(default)]
        seconds: f64,
        /// The undo step the call made in MurmelCraft, counted from 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<usize>,
    },
    /// A question to you before a call runs.
    Ask {
        /// The id of the call it is about.
        id: String,
        tool: String,
        kind: Kind,
        /// Why it asks, in one sentence.
        why: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<Answer>,
    },
    /// A note of the chat itself: stopped, a problem with the assistant.
    Note {
        text: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        problem: bool,
    },
}

/// One conversation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub id: u32,
    /// The first line you typed, shortened.
    pub title: String,
    /// The provider that answered last (`commands`, `claude-code`, …).
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// Tokens sent and received, as the providers count them.
    #[serde(default)]
    pub tokens_in: u64,
    #[serde(default)]
    pub tokens_out: u64,
    /// Dollars spent, at list prices (services with keys only).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cost_usd: f64,
    /// The provider's own id of the conversation (Claude Code's session
    /// id), to go on with it; empty for providers without one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session: String,
    /// You allowed the assistant's scripts in this chat. Never kept in a
    /// file: a chat opened again asks again.
    #[serde(skip)]
    pub scripts_allowed: bool,
}

impl Chat {
    /// The tool and the input of the call with `id`, if any.
    pub fn call(&self, id: &str) -> Option<(&str, &Value)> {
        self.entries.iter().rev().find_map(|e| match e {
            Entry::Call {
                id: i, tool, input, ..
            } if i == id => Some((tool.as_str(), input)),
            _ => None,
        })
    }

    /// The call with `id`, if any.
    pub fn call_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .rev()
            .find(|e| matches!(e, Entry::Call { id: i, .. } if i == id))
    }

    /// The question about the call with `id` still open, if any.
    pub fn ask_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .rev()
            .find(|e| matches!(e, Entry::Ask { id: i, answer: None, .. } if i == id))
    }

    /// Add answer text: to the assistant's last entry when it is the
    /// last one, else as a new entry.
    pub fn say(&mut self, text: &str) {
        if let Some(Entry::Assistant { text: t }) = self.entries.last_mut() {
            t.push_str(text);
        } else {
            self.entries.push(Entry::Assistant { text: text.into() });
        }
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// The title of a chat from its first line: at most 48 characters, cut
/// at a word.
pub fn title_of(line: &str) -> String {
    // the paths attached are not what you asked: the title is your
    // words, or the names of the files when you typed none
    let (typed, files) = split_files(line);
    let named;
    let line = if typed.trim().is_empty() && !files.is_empty() {
        named = files
            .iter()
            .map(|f| f.rsplit(['/', '\\']).next().unwrap_or(f))
            .collect::<Vec<_>>()
            .join(", ");
        named.as_str()
    } else {
        typed
    };
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 48 {
        return line;
    }
    let cut: String = line.chars().take(48).collect();
    match cut.rfind(' ') {
        Some(i) if i > 20 => format!("{}…", &cut[..i]),
        _ => format!("{cut}…"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a long first line makes a short title cut at a word,
    /// and a short one stays as typed (whitespace folded). Breaks when
    /// the cut counts bytes (a split umlaut panics) or drops the mark.
    #[test]
    fn titles_are_short_and_cut_at_words() {
        assert_eq!(title_of("  show   the mesh "), "show the mesh");
        let t = title_of(
            "Mesh the manifold with prism layers on all the walls and then run the solver",
        );
        assert!(t.ends_with('…') && t.chars().count() <= 49, "{t}");
        assert!(!t.contains("  "));
        let u = title_of(&"ü".repeat(60));
        assert_eq!(u.chars().count(), 49);
    }

    /// Invariant: answer text streamed in pieces joins into one entry
    /// until another entry comes between. Breaks when each piece makes
    /// its own entry (the panel would show one word per row).
    #[test]
    fn pieces_of_an_answer_join() {
        let mut c = Chat::default();
        c.say("Hel");
        c.say("lo");
        c.entries.push(Entry::Note {
            text: "n".into(),
            problem: false,
        });
        c.say("again");
        assert_eq!(c.entries.len(), 3);
        assert_eq!(
            c.entries[0],
            Entry::Assistant {
                text: "Hello".into()
            }
        );
    }
}

/// The line that starts the list of files and folders named in a
/// message (what you dropped in or attached).
pub const FILES_MARK: &str = "Files and folders for this message:";

/// How a message of the chat itself to the assistant begins: a job in
/// the background ended. It stands where your messages do, but is not
/// yours and shows as a note.
pub const JOB_MARK: &str = "Message of the chat, not of the person: ";

/// `text` with the paths you attached named after it, one per line, the
/// way the assistant reads them and [`split_files`] finds them again.
pub fn with_files(text: &str, paths: &[std::path::PathBuf]) -> String {
    if paths.is_empty() {
        return text.to_string();
    }
    let mut s = text.trim_end().to_string();
    if !s.is_empty() {
        s.push_str("\n\n");
    }
    s.push_str(FILES_MARK);
    for p in paths {
        s.push_str("\n- ");
        s.push_str(&p.display().to_string());
    }
    s
}

/// A message as what you typed and the paths attached to it.
pub fn split_files(text: &str) -> (&str, Vec<&str>) {
    let Some(at) = text.rfind(FILES_MARK) else {
        return (text, Vec::new());
    };
    let list = &text[at + FILES_MARK.len()..];
    let mut paths = Vec::new();
    for line in list.lines().filter(|l| !l.trim().is_empty()) {
        match line.strip_prefix("- ") {
            Some(p) => paths.push(p.trim()),
            // not our list: the mark was part of what you typed
            None => return (text, Vec::new()),
        }
    }
    if paths.is_empty() {
        return (text, Vec::new());
    }
    (text[..at].trim_end(), paths)
}

#[cfg(test)]
mod files_tests {
    use std::path::PathBuf;

    use super::*;

    /// Invariant: the paths attached to a message come back exactly, and
    /// a message without any, or one that only quotes the mark, is left
    /// as typed. Breaks when the bubble shows the raw list instead of
    /// chips, or cuts off text you typed.
    #[test]
    fn attached_paths_round_trip() {
        let p = [
            PathBuf::from("/cad/wing v7.stl"),
            PathBuf::from("/cad/parts"),
        ];
        let m = with_files("Mesh this.", &p);
        assert_eq!(
            split_files(&m),
            ("Mesh this.", vec!["/cad/wing v7.stl", "/cad/parts"])
        );
        assert_eq!(split_files(&with_files("", &p[..1])).0, "");
        assert_eq!(with_files("plain", &[]), "plain");
        assert_eq!(split_files("plain"), ("plain", vec![]));
        let quoted = format!("what does \"{FILES_MARK}\" mean?");
        assert_eq!(split_files(&quoted), (quoted.as_str(), vec![]));
    }
}
