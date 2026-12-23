//! The window, driven headless through egui_kittest: the side panel with
//! the chats, the folders and files and the three programs, a line sent
//! and answered, files dropped on the window, the message box at any
//! size, and the accessibility tree a screen reader sees.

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
        .with_size(egui::vec2(920.0, 680.0))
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
    for _ in 0..1500 {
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
/// can do, the project folder by its name, and the shared chat panel; a
/// line typed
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
    for band in ["Chats", "Folders and files", "Programs"] {
        assert!(shows(&h, band), "{band}");
    }
    let folder = project.file_name().unwrap().to_string_lossy().to_string();
    assert!(shows(&h, &folder));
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
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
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
        // the message box keeps a margin to the window's edge: its
        // frame must not end under the window's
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

/// Invariant (the maintainer's cards of 2026-12-09): a file and a folder
/// dropped on the window join the project's Folders and files (kept in
/// murmel-agents.toml, read only) and are named in the message being
/// written; sending it tells the assistant their paths; a path inside the
/// project is named but needs no entry; Remove takes an entry out again.
/// Breaks when a drop is ignored, opens something, lands in the list
/// twice, or the message goes out without the paths.
#[test]
fn dropped_files_join_the_project_and_the_message() {
    let config = tmp("config-drop");
    let project = tmp("project-drop");
    let lib = tmp("lib-drop");
    std::fs::write(lib.join("wing.stl"), b"solid").unwrap();
    std::fs::write(project.join("inside.stl"), b"solid").unwrap();
    let mut h = harness(config.clone(), project.clone());
    let file = lib.join("wing.stl").canonicalize().unwrap();
    let folder = lib.canonicalize().unwrap();
    h.state_mut().add_paths(
        vec![file.clone(), folder.clone(), project.join("inside.stl")],
        true,
    );
    h.state_mut().add_paths(vec![file.clone()], true);
    h.run_steps(2);
    let rules = murmel_chat::Rules::read(&project).unwrap();
    // the file lists folders first
    assert_eq!(rules.read_paths(), vec![folder.clone(), file.clone()]);
    assert_eq!(h.state().panel.attached.len(), 3);
    assert!(shows(&h, "wing.stl"));
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");

    h.state_mut().test_brain = Some(Box::new(|| -> Box<dyn Brain> {
        Box::new(ScriptBrain::new(vec![vec![Step::Say("Read.".into())]]))
    }));
    h.get_by_label("Message").type_text("mesh these");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut h);
    let chat = h.state().conv.chat().unwrap();
    let Some(murmel_chat::Entry::User { text }) = chat.entries.first() else {
        panic!("{:?}", chat.entries);
    };
    let (typed, files) = murmel_chat::model::split_files(text);
    assert_eq!(typed, "mesh these");
    assert_eq!(files.len(), 3);
    assert_eq!(files[0], file.display().to_string());
    assert_eq!(chat.title, "mesh these");
    assert!(h.state().panel.attached.is_empty());

    // Remove takes the folder out of the list again
    let name = format!("Remove {}", folder.display());
    h.get_by_label(&name).click();
    h.run_steps(2);
    assert_eq!(
        murmel_chat::Rules::read(&project).unwrap().read_paths(),
        vec![file]
    );
    for d in [&config, &project, &lib] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: in a narrow window the side panel is folded away and one
/// button brings it over the conversation; in a wide one it shows beside
/// it and can be hidden. Breaks when a narrow window (MurmelCraft's
/// docked chat) loses the chats, folders and programs altogether, or the
/// side panel squeezes the conversation.
#[test]
fn the_side_panel_folds_in_a_narrow_window() {
    let config = tmp("config-narrow");
    let project = tmp("project-narrow");
    let mut h = harness(config.clone(), project.clone());
    assert!(shows(&h, "Programs"));
    h.get_by_label("Hide the side panel").click();
    h.run_steps(2);
    assert!(!shows(&h, "Programs"));
    h.get_by_label("Show chats, folders and programs").click();
    h.run_steps(2);
    assert!(shows(&h, "Programs"));

    h.set_size(egui::vec2(420.0, 600.0));
    h.run_steps(3);
    assert!(!shows(&h, "Programs"));
    assert!(h.query_by_label("Message").is_some());
    h.get_by_label("Show chats, folders and programs").click();
    h.run_steps(2);
    assert!(shows(&h, "Programs"));
    assert!(h.query_by_label("Message").is_none());
    h.get_by_label("Hide the side panel").click();
    h.run_steps(2);
    assert!(h.query_by_label("Message").is_some());
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// Invariant (card of 2026-12-23): the globe beside the assistant says
/// whether it may search the web, a click changes it and the choice is
/// kept for the next start; it cannot be pressed for an assistant without
/// a web search; a search shows as a step whose pages open as links, and
/// a page the answer names is a link. Breaks when the switch does not
/// reach the conversation or its settings, or the sources cannot be
/// opened.
#[test]
fn the_web_switch_and_the_sources() {
    use murmel_chat::web::{Source, WebEnd, WebStep};
    let config = tmp("web-config");
    let project = tmp("web-project");
    let mut h = harness(config.clone(), project.clone());
    assert_eq!(h.state().conv.provider, "claude-code");
    assert!(h.state().conv.web);
    h.get_by_label("Search the web").click();
    h.run_steps(2);
    assert!(!h.state().conv.web);
    assert!(!crate::store::Settings::read(&config).0.web);
    h.get_by_label("Search the web").click();
    h.run_steps(2);
    assert!(h.state().conv.web);

    h.state_mut().test_brain = Some(Box::new(|| -> Box<dyn Brain> {
        let s = WebStep::search("1", "fluidic oscillator geometry");
        let end = WebEnd {
            sources: vec![Source {
                title: "Fluidic oscillators".into(),
                url: "https://example.org/oscillator".into(),
            }],
            ..Default::default()
        };
        Box::new(ScriptBrain::new(vec![vec![
            Step::Web(s.clone()),
            Step::Web(s.ended(end)),
            Step::Say("See [this page](https://example.org/oscillator).".into()),
        ]]))
    }));
    h.get_by_label("Message").focus();
    h.run_steps(1);
    h.get_by_label("Message").type_text("check online");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut h);
    assert!(h.query_by_label("this page").is_some());
    // the answer ended: its steps are folded
    h.get_by_label_contains("1 step").click();
    h.run_steps(2);
    let row = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Search the web"))
        .map(|n| n.click());
    assert!(row.is_some(), "the search is a row");
    h.run_steps(2);
    assert!(
        h.query_by_label("Fluidic oscillators (example.org)")
            .is_some()
    );
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    if let Some(dir) = std::env::var_os("RATSCH_WEB_PICTURE") {
        h.render().unwrap().save(dir).unwrap();
    }

    h.state_mut().conv.provider = "local".into();
    h.run_steps(2);
    let off = h
        .get_all_by_label("Search the web")
        .any(|n| n.accesskit_node().is_disabled());
    assert!(off, "a local model has no web search");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// Invariant (the maintainer's cards of 2026-12-23): the assistant writes
/// a script and asks to run it on a card that shows the script's text and
/// whether it is fenced in; "Allow scripts in this chat" is offered only
/// with a fence; "Run once" runs it, and the opened step shows what it
/// printed. Breaks when a script could be allowed unseen. No other test
/// draws this card.
#[test]
fn a_script_is_shown_before_it_runs() {
    let config = tmp("py-config");
    let project = tmp("py-project");
    let mut h = harness(config.clone(), project.clone());
    if murmel_chat::python::find("", &murmel_chat::Roots::default()).is_err() {
        eprintln!("skipped: no Python on this computer");
        return;
    }
    let text = "import math\n\nh, k, t, L = 35.0, 200.0, 1e-3, 0.02\n\
                m = math.sqrt(2 * h / (k * t))\n\
                print(f\"fin efficiency {math.tanh(m * L) / (m * L):.3f}\")\n";
    h.state_mut().test_brain = Some(Box::new(move || -> Box<dyn Brain> {
        Box::new(ScriptBrain::new(vec![vec![
            Step::Call(
                "files.write".into(),
                json!({"path": "fin.py", "text": text}),
            ),
            Step::Call("python.run".into(), json!({"script": "fin.py"})),
            Step::Say("The fin is 95 % efficient.".into()),
        ]]))
    }));
    h.get_by_label("Message").focus();
    h.run_steps(1);
    h.get_by_label("Message").type_text("how good is the fin?");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut h);
    h.run_steps(3);
    assert!(h.state().conv.waiting().is_some());
    assert!(shows(&h, "math.tanh(m * L)"), "the card shows the script");
    let fenced = murmel_chat::fence::fence().is_some();
    assert_eq!(shows(&h, "Allow scripts in this chat"), fenced);
    assert_eq!(shows(&h, "NOT fenced in"), !fenced);
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    let picture = |h: &mut Harness<'_, RatschApp>, name: &str| {
        if let Some(d) = std::env::var_os("RATSCH_PYTHON_PICTURES") {
            h.render()
                .unwrap()
                .save(std::path::Path::new(&d).join(name))
                .unwrap();
        }
    };
    picture(&mut h, "card.png");
    h.get_by_label("Run once").click();
    settle(&mut h);
    h.get_by_label_contains("2 steps").click();
    h.run_steps(2);
    assert!(
        shows(&h, "fin efficiency 0.956"),
        "its last line is in the row"
    );
    h.get_all_by_label("Run a Python script")
        .next()
        .unwrap()
        .click();
    h.run_steps(3);
    assert!(shows(&h, "Output"));
    picture(&mut h, "steps.png");
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// Invariant (the maintainer's card of 2026-12-23): a script that takes
/// long goes on as a job above the message box, with what it printed and
/// a named button that ends it, while the box takes and sends the next
/// line. Breaks when the running job is out of sight or keeps the window
/// busy. The conversation's own test has no window.
#[test]
fn a_long_script_runs_beside_the_chat() {
    let config = tmp("job-config");
    let project = tmp("job-project");
    let mut h = harness(config.clone(), project.clone());
    if murmel_chat::python::find("", &murmel_chat::Roots::default()).is_err() {
        eprintln!("skipped: no Python on this computer");
        return;
    }
    std::fs::create_dir_all(project.join("scripts")).unwrap();
    std::fs::write(
        project.join("scripts/slow.py"),
        "import time\nprint('step 3 of 200', flush=True)\ntime.sleep(60)\n",
    )
    .unwrap();
    h.state_mut().conv.background_after = std::time::Duration::from_millis(500);
    h.state_mut().test_brain = Some(Box::new(|| -> Box<dyn Brain> {
        Box::new(ScriptBrain::new(vec![
            vec![
                Step::Call("python.run".into(), json!({"script": "slow.py"})),
                Step::Say("It runs; I tell you when it is done.".into()),
            ],
            vec![Step::Say("You ended it after a few steps.".into())],
        ]))
    }));
    h.get_by_label("Message").focus();
    h.run_steps(1);
    h.get_by_label("Message").type_text("run the study");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut h);
    h.get_by_label("Run once").click();
    h.run_steps(2);
    settle(&mut h);
    assert!(!h.state().conv.busy());
    assert!(shows(&h, "step 3 of 200"), "{:?}", h.state().conv.jobs());
    let end = "End this job: Run a Python script";
    let row = h.get_by_label(end).rect();
    let send = h.get_by_label("Send").rect();
    assert!(send.bottom() - row.top() < 220.0, "the row took the room");
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    if let Some(d) = std::env::var_os("RATSCH_PYTHON_PICTURES") {
        h.render()
            .unwrap()
            .save(std::path::Path::new(&d).join("job.png"))
            .unwrap();
    }
    h.get_by_label(end).click();
    for _ in 0..1500 {
        h.step();
        if !h.state().conv.active() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    h.run_steps(2);
    assert!(h.query_by_label(end).is_none());
    assert!(shows(&h, "You ended it after a few steps."));
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// A brain that answers only once the test lets it.
struct Held(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Brain for Held {
    fn turn(
        &mut self,
        _: murmel_chat::TurnRequest,
        link: &murmel_chat::Link,
    ) -> Result<(), String> {
        while !self.0.load(std::sync::atomic::Ordering::SeqCst) && !link.stopped() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        link.say("Here.");
        Ok(())
    }
}

/// Invariant: while the assistant answers, the message box still takes
/// what you type, Cmd/Ctrl+Enter does not send it into the running
/// answer, and once the answer ended it sends; plain Enter never sends
/// (the maintainer's card of 2026-12-09: Enter starts a new line). Breaks if the box is switched
/// off for the whole answer again (the next thought had to wait), or if
/// Enter sends a second line into a turn under way (`CHAT002`). No other
/// test holds an answer open.
#[test]
fn the_next_message_is_written_while_the_assistant_answers() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let config = tmp("held-config");
    let project = tmp("held-project");
    let mut h = harness(config.clone(), project.clone());
    let go = std::sync::Arc::new(AtomicBool::new(false));
    let g = go.clone();
    h.state_mut().test_brain = Some(Box::new(move || -> Box<dyn Brain> {
        Box::new(Held(g.clone()))
    }));
    h.get_by_label("Message").type_text("first");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().conv.busy(), "the answer is held open");
    let input = h.get_by_label("Message");
    assert!(
        !input.accesskit_node().is_disabled(),
        "the box takes typing"
    );
    input.focus();
    input.type_text("second");
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    h.run_steps(2);
    let users = |h: &Harness<'_, RatschApp>| {
        h.state()
            .conv
            .chat()
            .map(|c| {
                c.entries
                    .iter()
                    .filter(|e| matches!(e, murmel_chat::Entry::User { .. }))
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(users(&h), 1, "nothing is sent into a running answer");
    assert!(shows(&h, "Stop"));
    go.store(true, Ordering::SeqCst);
    settle(&mut h);
    assert!(shows(&h, "Here."));
    h.get_by_label("Message").focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(users(&h), 1, "plain Enter starts a new line");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut h);
    assert_eq!(users(&h), 2, "the kept text is sent after the answer");
    let p = problems(&h);
    assert!(p.is_empty(), "{p:?}");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&project);
}

/// The recipe of the window's pictures (not a check): with
/// `RATSCH_PICTURES=<folder>` it draws the window with a chat under way,
/// wide and narrow, dark and light, with wgpu (needs a GPU or lavapipe).
#[test]
fn pictures() {
    let Ok(out) = std::env::var("RATSCH_PICTURES") else {
        return;
    };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    for (name, size, dark) in [
        ("wide-dark", egui::vec2(920.0, 680.0), true),
        ("wide-light", egui::vec2(920.0, 680.0), false),
        ("narrow-dark", egui::vec2(420.0, 680.0), true),
        ("empty-dark", egui::vec2(920.0, 680.0), true),
        ("ask-dark", egui::vec2(920.0, 680.0), true),
    ] {
        let config = tmp("config-pic");
        let project = std::env::temp_dir().join("heatsink");
        let lib = std::env::temp_dir().join("cad").join("parts");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&lib).unwrap();
        let _ = std::fs::remove_file(project.join("murmel-agents.toml"));
        std::fs::write(lib.join("wing_v7.stl"), vec![0u8; 4_120_000]).unwrap();
        std::fs::write(lib.join("flap.stl"), b"x").unwrap();
        let (c, p) = (config.clone(), project.clone());
        let mut h = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(2.0)
            .wgpu()
            .build_eframe(move |cc| {
                RatschApp::new(
                    cc,
                    Options {
                        config: Some(c.clone()),
                        project: Some(p.clone()),
                    },
                )
            });
        h.state_mut().settings.dark = dark;
        h.run_steps(3);
        if name != "empty-dark" {
            h.state_mut()
                .add_paths(vec![lib.clone(), lib.join("wing_v7.stl")], false);
            let ask = name == "ask-dark";
            h.state_mut().test_brain = Some(Box::new(move || -> Box<dyn Brain> {
                let mut steps = vec![
                    Step::Call("murmel.view.fit".into(), json!({})),
                    Step::Call("kofl.surface.check".into(), json!({"path": "wing_v7.stl"})),
                ];
                if ask {
                    steps.push(Step::Call(
                        "kofl.mesh.build".into(),
                        json!({"path": "wing_v7.stl"}),
                    ));
                }
                steps.push(Step::Say(
                    "The surface is closed and in one piece. I started the build into \
                     `meshes/wing_v7` with **5 prism layers**.\n\n- 4.1 M cells\n- worst \
                     cells at the trailing edge"
                        .into(),
                ));
                Box::new(ScriptBrain::new(vec![steps]))
            }));
            h.state_mut().panel.attach(lib.join("wing_v7.stl"));
            h.get_by_label("Message")
                .type_text("Mesh wing_v7.stl with 5 prism layers and show me the worst cells.");
            h.run_steps(1);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
            settle(&mut h);
            if !ask {
                h.state_mut().panel.attach(lib.clone());
            }
        }
        h.run_steps(4);
        let img = h.render().unwrap();
        img.save(out.join(format!("ratsch-{name}.png"))).unwrap();
        let _ = std::fs::remove_dir_all(&config);
    }
}

/// The README picture of Ratsch (not a check): in the project folder
/// `RATSCH_README_PROJECT` the chat runs the real calls of
/// `RATSCH_README_STEPS` (a JSON list of `[tool, input]`) through the
/// installed programs (`MURMEL_KOFL`, `MURMEL_FOEHN`, `MURMEL_CLI`),
/// each long job allowed once on its card, after the message
/// `RATSCH_README_ASK` with `RATSCH_README_FILE` attached. No assistant
/// can sign in where the pictures are made, so the sentences of the
/// answer are `RATSCH_README_SAY`, written from the real results; the
/// calls and what they return are the programs' own.
/// `RATSCH_README_OUT` is the folder of `ratsch.png`.
#[test]
#[ignore = "README picture: needs RATSCH_README_PROJECT, RATSCH_README_OUT, the programs and a GPU or lavapipe"]
fn readme_picture() {
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
    let project = PathBuf::from(env("RATSCH_README_PROJECT"));
    let out = PathBuf::from(env("RATSCH_README_OUT"));
    let file = env("RATSCH_README_FILE");
    let ask = env("RATSCH_README_ASK");
    let steps: Vec<(String, serde_json::Value)> =
        serde_json::from_str(&env("RATSCH_README_STEPS")).unwrap();
    let say = std::env::var("RATSCH_README_SAY").unwrap_or_else(|_| "(the answer)".into());
    let size: Vec<f32> = std::env::var("RATSCH_README_SIZE")
        .unwrap_or_else(|_| "1000,700".into())
        .split(',')
        .map(|x| x.trim().parse().unwrap())
        .collect();
    let config = tmp("config-readme");
    let (c, p) = (config.clone(), project.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |cc| {
            RatschApp::new(
                cc,
                Options {
                    config: Some(c.clone()),
                    project: Some(p.clone()),
                },
            )
        });
    h.state_mut().settings.dark =
        std::env::var("RATSCH_README_THEME").map_or(true, |t| t != "light");
    h.run_steps(3);
    h.state_mut().test_brain = Some(Box::new(move || -> Box<dyn Brain> {
        let mut script: Vec<Step> = steps
            .iter()
            .map(|(t, i)| Step::Call(t.clone(), i.clone()))
            .collect();
        script.push(Step::Say(say.clone()));
        let mut brain = ScriptBrain::new(vec![script]);
        brain.usage = None;
        Box::new(brain)
    }));
    h.state_mut().panel.attach(project.join(&file));
    h.get_by_label("Message").type_text(&ask);
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    // Up to an hour: each long job asks first, then runs.
    for _ in 0..360_000 {
        h.step();
        let (busy, waiting) = {
            let s = h.state();
            (s.conv.busy(), s.conv.waiting().is_some())
        };
        if waiting {
            h.run_steps(2);
            h.get_by_label("Allow once").click();
            h.run_steps(2);
        } else if !busy {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    if let Some(n) = h.query_all_by_label_contains(" steps").last() {
        n.click();
    }
    h.run_steps(6);
    std::fs::create_dir_all(&out).unwrap();
    h.render().unwrap().save(out.join("ratsch.png")).unwrap();
    let _ = std::fs::remove_dir_all(&config);
}
