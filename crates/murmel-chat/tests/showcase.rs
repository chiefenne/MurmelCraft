//! The finned pipe from one prompt, with the real programs and a scripted
//! assistant: KoflCraft's mesh of water, metal and air, the FoehnCraft
//! case written from the chat, the run in the background and the fin
//! efficiency as a 3D field.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::field_reassign_with_default
)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use murmel_chat::brain::{ScriptBrain, Step};
use murmel_chat::conversation::{Conversation, Deferred, Outcome, ToolHost};
use murmel_chat::hub::{Hub, tool_infos};
use murmel_chat::model::{Answer, CallState, Entry};
use murmel_chat::policy::{Roots, ToolInfo};
use serde_json::{Value, json};

struct Host {
    home: PathBuf,
    hub: Hub,
}

impl ToolHost for Host {
    fn tools(&self) -> Vec<ToolInfo> {
        tool_infos(&self.hub.servers)
    }

    fn roots(&self) -> Roots {
        Roots {
            home: Some(self.home.clone()),
            ..Default::default()
        }
    }

    fn call_later(&mut self, tool: &str, input: &Value, yours: bool) -> Option<Deferred> {
        self.hub.call_later(tool, input, yours)
    }

    fn call(&mut self, tool: &str, _: Value) -> Outcome {
        panic!("no program answers {tool}");
    }
}

/// Invariant: the chat's own tools and the programs' carry the showcase
/// from the numbers of the prompt to the field, with the run in the
/// background and no step outside the project's folders. Four steps of the
/// solver show the chain, not a converged result; `MURMEL_SHOWCASE_STEPS`
/// takes more. Skipped unless `MURMEL_KOFL`,
/// `MURMEL_FOEHN` and `MURMEL_STARTER_PYTHON` (with numpy and h5py) name
/// the programs; run it by hand after a change of any of them.
#[test]
fn the_finned_pipe_runs_from_one_prompt() {
    let Ok(py) = std::env::var("MURMEL_STARTER_PYTHON") else {
        eprintln!("MURMEL_STARTER_PYTHON not set: the showcase is not tried");
        return;
    };
    if std::env::var_os("MURMEL_KOFL").is_none() || std::env::var_os("MURMEL_FOEHN").is_none() {
        eprintln!("MURMEL_KOFL / MURMEL_FOEHN not set: the showcase is not tried");
        return;
    }
    let steps = std::env::var("MURMEL_SHOWCASE_STEPS").unwrap_or("4".into());
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/fence-tests")
        .join(format!("showcase-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let home = home.canonicalize().unwrap();
    let mut hub = Hub::default();
    hub.ensure(&home, &home.join(".state"));
    assert!(hub.problems.is_empty(), "{:?}", hub.problems);
    let mut host = Host {
        home: home.clone(),
        hub,
    };
    let mut c = Conversation::default();
    c.background = true;
    c.python = py;
    let call = |tool: &str, input: Value| Step::Call(tool.into(), input);
    let brain = ScriptBrain::new(vec![
        vec![
            call(
                "kofl.block.template",
                json!({
                    "config": {
                        "template": "finned_pipe",
                        "outer_diameter": 0.02, "wall_thickness": 0.002, "length": 0.06,
                        "fins": {"count": 8, "thickness": 0.001, "length": 0.02},
                        "air_box": {"upstream": 0.08, "downstream": 0.16, "side": 0.08},
                    },
                    "output": "meshes/fins/pipe.json",
                }),
            ),
            call(
                "kofl.mesh.build",
                json!({"geometry": "meshes/fins/pipe.json", "output": "meshes/fins/mesh"}),
            ),
            call("files.starter", json!({"name": "finned_pipe.toml"})),
            call(
                "files.edit",
                json!({
                    "path": "finned_pipe.toml",
                    "old_text": "max_iterations = 400\nlog_every = 20",
                    "new_text": format!("max_iterations = {steps}\nlog_every = 20"),
                }),
            ),
            call(
                "foehn.case.check",
                json!({"case": "cases/finned_pipe.toml", "out": "runs/fins"}),
            ),
            call(
                "foehn.flow.run",
                json!({"case": "cases/finned_pipe.toml", "out": "runs/fins"}),
            ),
            Step::Say("It runs; I will look at the fins when it ends.".into()),
        ],
        vec![
            call("files.starter", json!({"name": "fin_efficiency.py"})),
            call(
                "python.run",
                json!({"script": "fin_efficiency.py", "args": [
                    "runs/fins/fields.vtkhdf", "runs/fins/fins.vtkhdf",
                    "--radius", "0.01", "--fins", "8", "--air", "333.15",
                ]}),
            ),
            Step::Say("done".into()),
        ],
    ]);
    c.background_after = Duration::from_secs(5);
    c.send(
        "lets work on a heat exchange element",
        "script",
        Box::new(brain),
        &mut host,
    )
    .unwrap();
    let start = Instant::now();
    let mut jobs = 0;
    while c.active() {
        c.pump(&mut host);
        jobs = jobs.max(c.jobs().len());
        if let Some(id) = c.waiting().map(|w| w.0.to_string()) {
            c.answer(&id, Answer::Once, &mut host).unwrap();
        }
        assert!(
            start.elapsed() < Duration::from_secs(3600),
            "{:?}",
            c.chat()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut table = String::new();
    for e in &c.chat().unwrap().entries {
        if let Entry::Call {
            tool,
            state,
            summary,
            result,
            seconds,
            ..
        } = e
        {
            eprintln!("{tool}: {state:?} {summary} ({seconds:.1} s)");
            assert_eq!(*state, CallState::Finished, "{tool}: {result:#}");
            if tool == "python.run" {
                table = result["output"].as_str().unwrap().into();
            }
        }
    }
    eprintln!("{table}");
    assert_eq!(jobs, 1, "the run went on in the background");
    assert!(table.contains("all 8 fins: 0."), "{table}");
    assert!(home.join("runs/fins/fins.vtkhdf").is_file());
    c.shut_down();
    if std::env::var_os("MURMEL_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(home);
    }
}
