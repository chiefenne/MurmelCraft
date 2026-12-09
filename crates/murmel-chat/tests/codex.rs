//! The Codex brain against a stand-in for `codex app-server`
//! (`fake_codex.py`), through the real relay program: the handshake, a
//! new thread, a command approval declined, the call back through MCP to
//! the conversation, the streamed answer with its tokens, and the thread
//! id kept.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use murmel_chat::codex::Codex;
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

/// A python 3.11 or newer (tomllib), if any.
fn python() -> Option<PathBuf> {
    ["python3", "python"].iter().find_map(|p| {
        std::process::Command::new(p)
            .args(["-c", "import tomllib"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|_| PathBuf::from(p))
    })
}

/// Invariant: a line sent to Codex goes through the app server's
/// handshake and a new thread (the stale one is not found), Codex's own
/// command is declined, our tool's call comes back through the relay and
/// runs (one row), the streamed text and the tokens land in the chat,
/// and the thread id is kept. Breaks if the protocol, the relay or the
/// declining break; the unit tests check each piece alone.
#[test]
fn a_line_goes_through_codex_and_the_relay() {
    let Some(py) = python() else {
        eprintln!("no python 3.11: the stand-in for Codex cannot run");
        return;
    };
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fake_codex.py");
    let wrapper = std::env::temp_dir().join(format!("fake-codex-{}", std::process::id()));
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
    let mut brain =
        Codex::new(wrapper, "old-thread".into()).with_relay(relay, vec!["--chat-relay".into()]);
    brain.own_servers = Vec::new();
    let mut conv = Conversation::default();
    let mut host = Host { ran: Vec::new() };
    conv.send("fit please", "codex", Box::new(brain), &mut host)
        .unwrap();
    let chat = conv.chat().unwrap();
    let text: String = chat
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Assistant { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        text, "You said fit please. fitted (1 tools)",
        "{:?}",
        chat.entries
    );
    assert_eq!(host.ran, ["view.fit"]);
    assert!(chat.entries.iter().any(|e| matches!(
        e,
        Entry::Call { tool, state: CallState::Finished, .. } if tool == "view.fit"
    )));
    assert_eq!((chat.tokens_in, chat.tokens_out), (80, 9));
    assert_eq!(chat.session, "fake-thread");
    // the same brain answers the next line in the same process
    let brain = conv.take_brain("codex").unwrap();
    conv.send("again", "codex", brain, &mut host).unwrap();
    assert_eq!(host.ran.len(), 2);
}
