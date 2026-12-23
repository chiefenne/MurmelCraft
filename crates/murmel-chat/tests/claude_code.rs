//! The Claude Code brain against a stand-in for `claude -p`
//! (`fake_claude.py`), through the real relay program: the line goes in,
//! the call comes back through MCP to the conversation and runs, the
//! answer streams back with its tokens and the session id is kept.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use murmel_chat::claude_code::ClaudeCode;
use murmel_chat::{CallState, Conversation, Entry, Outcome, Roots, ToolHost, ToolInfo};
use serde_json::{Value, json};

struct Host {
    ran: Vec<String>,
}

impl ToolHost for Host {
    fn tools(&self) -> Vec<ToolInfo> {
        vec![ToolInfo {
            name: "view.fit".into(),
            description: "Fit the view".into(),
            schema: json!({"type": "object"}),
            ..Default::default()
        }]
    }
    fn roots(&self) -> Roots {
        Roots::default()
    }
    fn call(&mut self, tool: &str, _input: Value) -> Outcome {
        self.ran.push(tool.into());
        Outcome {
            ok: true,
            result: json!({"view": "fitted"}),
            summary: "done".into(),
            images: Vec::new(),
            step: Some(1),
            seconds: 0.0,
        }
    }
}

fn python() -> Option<PathBuf> {
    ["python3", "python"].iter().find_map(|p| {
        std::process::Command::new(p)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|_| PathBuf::from(p))
    })
}

/// Invariant: a line sent to Claude Code comes back as a call of our
/// tool through the relay, which the conversation runs (one row), the
/// streamed text and the tokens land in the chat, and the session id is
/// kept for the next start. Breaks if the relay, the tool names or the
/// stream reading break; the unit tests check each piece alone.
#[test]
fn a_line_goes_through_claude_code_and_the_relay() {
    let Some(py) = python() else {
        eprintln!("no python: the stand-in for Claude Code cannot run");
        return;
    };
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fake_claude.py");
    // `claude` is python with the script as its first argument
    let wrapper = std::env::temp_dir().join(format!("fake-claude-{}", std::process::id()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nexec {} {} \"$@\"\n",
                py.display(),
                script.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    {
        eprintln!("the stand-in runs on Unix only");
        return;
    }
    let relay = PathBuf::from(env!("CARGO_BIN_EXE_murmel-chat-relay"));
    let brain =
        ClaudeCode::new(wrapper, String::new()).with_relay(relay, vec!["--chat-relay".into()]);
    let mut conv = Conversation::default();
    let mut host = Host { ran: Vec::new() };
    conv.send("fit please", "claude-code", Box::new(brain), &mut host)
        .unwrap();
    assert_eq!(host.ran, ["view.fit"]);
    let chat = conv.chat().unwrap();
    let text: String = chat
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Assistant { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "You said fit please. fitted (1 tools)");
    assert!(chat.entries.iter().any(|e| matches!(
        e,
        Entry::Call { tool, state: CallState::Finished, .. } if tool == "view.fit"
    )));
    assert_eq!((chat.tokens_in, chat.tokens_out), (100, 20));
    assert_eq!(chat.session, "fake-session");
    // the same brain answers the next line in the same process
    let brain = conv.take_brain("claude-code").unwrap();
    conv.send("again", "claude-code", brain, &mut host).unwrap();
    assert_eq!(host.ran.len(), 2);
    // its web search showed as a step with its page, once a turn
    let searches = |conv: &Conversation| {
        conv.chat()
            .unwrap()
            .entries
            .iter()
            .filter(|e| {
                matches!(e, Entry::Call { tool, state: CallState::Finished, result, .. }
                    if tool == "web.search" && result["pages"][0]["url"] == "https://a.org")
            })
            .count()
    };
    assert_eq!(searches(&conv), 2);
    // switched off, it starts anew without its web tools
    conv.web = false;
    let brain = conv.take_brain("claude-code").unwrap();
    conv.send("offline", "claude-code", brain, &mut host)
        .unwrap();
    assert_eq!(searches(&conv), 2);
    // an answer that did not come in pieces is still shown
    let brain = conv.take_brain("claude-code").unwrap();
    conv.send("whole", "claude-code", brain, &mut host).unwrap();
    assert!(matches!(
        conv.chat().unwrap().entries.last(),
        Some(Entry::Assistant { text }) if text == "All at once."
    ));
}
