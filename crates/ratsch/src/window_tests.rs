//! The window, driven headless through egui_kittest: the three programs
//! in the top row, a line sent and answered, a call that asks first, and
//! the accessibility tree a screen reader sees.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use murmel_chat::{Brain, ScriptBrain, Step};
use serde_json::json;

use crate::window::{Options, RatschApp};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ratsch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn harness(config: PathBuf, project: PathBuf) -> Harness<'static, RatschApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 760.0))
        .build_eframe(move |cc| {
            RatschApp::new(
                cc,
                Options {
                    config: Some(config.clone()),
                    project: Some(project.clone()),
                },
            )
        });
    h.run_steps(2);
    h
}

fn shows(h: &Harness<'_, RatschApp>, part: &str) -> bool {
    h.root().children_recursive().any(|n| {
        let a = n.accesskit_node();
        [a.label(), a.value()]
            .into_iter()
            .flatten()
            .any(|t| t.contains(part))
    })
}

/// Every control has a name, and no name holds an icon glyph.
fn problems(h: &Harness<'_, RatschApp>) -> Vec<String> {
    let mut out = h.unnamed_widgets();
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        if let Some(l) = a.label()
            && l.chars().any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
            && a.role() != egui::accesskit::Role::Label
        {
            out.push(format!("{:?} {l:?} holds an icon glyph", a.role()));
        }
    }
    out
}

fn settle(h: &mut Harness<'_, RatschApp>) {
    for _ in 0..300 {
        h.step();
        let s = h.state();
        if !s.conv.busy() || s.conv.waiting().is_some() {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the answer did not end");
}

/// Invariant: the window shows the three programs by name with what each
/// can do, the project folder, and the shared chat panel; a line typed
/// and sent with Enter is answered in the chat and the chat is kept in
/// the chats file for that folder, so it comes back at the next start;
/// a call of a program that is not running is refused in the chat, not
/// crashed on; every control keeps its name. Breaks if the panel's
/// actions stop reaching the conversation, the chats are not kept, or a
/// control loses its name. The panel's own test (MurmelCraft's window)
/// does not cover this window's wiring.
#[test]
fn a_line_is_answered_and_kept() {
    let config = tmp("config");
    let project = tmp("project");
    let mut h = harness(config.clone(), project.clone());
    for name in ["MurmelCraft", "KoflCraft", "FoehnCraft"] {
        assert!(shows(&h, name), "{name}");
    }
    assert!(shows(&h, &project.display().to_string()));
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");

    h.state_mut().test_brain = Some(Box::new(|| -> Box<dyn Brain> {
        Box::new(ScriptBrain::new(vec![vec![
            Step::Say("Servus! ".into()),
            Step::Call("kofl.mesh.build".into(), json!({})),
            Step::Say("Done.".into()),
        ]]))
    }));
    h.get_by_label("Message").type_text("build the mesh");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let s = h.state();
    let chat = s.conv.chat().unwrap();
    assert_eq!(chat.title, "build the mesh");
    let said: String = chat
        .entries
        .iter()
        .filter_map(|e| match e {
            murmel_chat::Entry::Assistant { text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(said.contains("Servus"), "{:?}", chat.entries);
    // no KoflCraft runs here: the call is refused, the turn goes on
    assert!(
        chat.entries.iter().any(|e| matches!(e,
            murmel_chat::Entry::Call { tool, state, .. }
                if tool == "kofl.mesh.build" && *state != murmel_chat::CallState::Finished)),
        "{:?}",
        chat.entries
    );
    assert!(shows(&h, "Servus"));
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");

    // the chat comes back in a new window on the same folder
    drop(h);
    let h = harness(config.clone(), project.clone());
    assert_eq!(
        h.state().conv.chat().map(|c| c.title.as_str()),
        Some("build the mesh")
    );
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// Invariant (the maintainer's Mac test, 2026-12-09): at any window size
/// the message input lies wholly inside the window, below the chat, and
/// shows at least four rows. Breaks if the panel goes back to guessing
/// the input's height (it was cut off at the bottom once the window was
/// resized) or the input shrinks to two rows again.
#[test]
fn the_input_stays_in_the_window_at_any_size() {
    let config = tmp("config-size");
    let project = tmp("project-size");
    let mut h = harness(config.clone(), project.clone());
    // Body text is 14 px (style.rs); four rows are at least 56 px
    let row = 14.0;
    for size in [
        egui::vec2(420.0, 480.0),
        egui::vec2(560.0, 760.0),
        egui::vec2(1200.0, 900.0),
        egui::vec2(700.0, 520.0),
    ] {
        h.set_size(size);
        h.run_steps(3);
        // the window's panels keep a 10 px margin at the edges; the chat
        // must end inside it, not under the frame
        let margin = 10.0;
        let r = h.get_by_label("Message").rect();
        assert!(
            r.bottom() <= size.y - margin + 0.5 && r.top() >= margin - 0.5,
            "{size:?}: input at {r:?}"
        );
        assert!(r.height() >= 4.0 * row, "{size:?}: input {r:?} row {row}");
        let send = h.get_by_label("Send").rect();
        assert!(
            send.bottom() <= size.y - margin + 0.5,
            "{size:?}: Send at {send:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}
