//! The hub's client of a program's MCP server against a stand-in
//! (`fake_program.py`): the handshake, the prefixed tools and their
//! kinds, progress, the program's own question answered after your
//! answer, and Stop.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use murmel_chat::Kind;
use murmel_chat::hub::{Server, tool_infos};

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

/// Invariant: a program's server starts, lists its tools under the
/// program's prefix with their kinds, a build reports progress, its
/// question is answered yes only when you allowed the call, and Stop
/// cancels a call under way. Breaks if the MCP client side, the routing
/// of answers or the cancelling break.
#[test]
fn a_program_runs_under_the_hub() {
    let Some(py) = python() else {
        eprintln!("no python: the stand-in program cannot run");
        return;
    };
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fake_program.py");
    let cwd = std::env::temp_dir().join(format!("murmel-hub-test-{}", std::process::id()));
    let s = Server::start(
        "kofl",
        "KoflCraft",
        &py,
        &[script.to_string_lossy().to_string()],
        &cwd,
    )
    .unwrap();
    let s = Arc::new(s);
    let infos = tool_infos(std::slice::from_ref(&s));
    let names: Vec<&str> = infos.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["kofl.mesh.build", "kofl.mesh.wait"]);
    assert_eq!(infos[0].kind, Some(Kind::Long));
    assert_eq!(infos[1].kind, Some(Kind::Look));
    assert!(infos[0].description.starts_with("KoflCraft: "));

    let stop = AtomicBool::new(false);
    let progress = Arc::new(Mutex::new(String::new()));
    let o = s.call(
        "mesh.build",
        serde_json::json!({}),
        true,
        &stop,
        progress.clone(),
    );
    assert!(o.ok, "{o:?}");
    assert_eq!(o.result["approved"], true);
    assert_eq!(*progress.lock().unwrap(), "50% meshing");
    let o = s.call(
        "mesh.build",
        serde_json::json!({}),
        false,
        &stop,
        Arc::default(),
    );
    assert!(!o.ok);
    assert_eq!(o.summary, "the person declined");

    let stop = Arc::new(AtomicBool::new(false));
    let s2 = s.clone();
    let st = stop.clone();
    let h = std::thread::spawn(move || {
        s2.call(
            "mesh.wait",
            serde_json::json!({}),
            false,
            &st,
            Arc::default(),
        )
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    stop.store(true, Ordering::Relaxed);
    let o = h.join().unwrap();
    assert!(!o.ok);
    assert_eq!(o.summary, "stopped by the person");
    assert!(s.alive());
}

/// Invariant: with the real programs named (`MURMEL_KOFL`,
/// `MURMEL_FOEHN`), the hub starts their servers for a project, lists
/// their tools under their prefixes and runs a read-only one. Skipped
/// without them (CI has neither); run it by hand after a change of
/// either program's MCP server.
#[test]
fn the_real_programs_run_under_the_hub_when_named() {
    if std::env::var_os("MURMEL_KOFL").is_none() && std::env::var_os("MURMEL_FOEHN").is_none() {
        eprintln!("MURMEL_KOFL / MURMEL_FOEHN not set: the real programs are not tried");
        return;
    }
    let home = std::env::temp_dir().join(format!("murmel-hub-real-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let mut hub = murmel_chat::hub::Hub::default();
    hub.ensure(&home, &home.join(".state"));
    assert!(hub.problems.is_empty(), "{:?}", hub.problems);
    let infos = tool_infos(&hub.servers);
    for (prefix, look) in [("kofl", "kofl.system.info"), ("foehn", "foehn.system.info")] {
        if !hub.servers.iter().any(|s| s.prefix == prefix) {
            continue;
        }
        assert!(infos.iter().any(|t| t.name == look), "{look}");
        let (s, name) = hub.route(look).unwrap();
        let o = s.call(
            &name,
            serde_json::json!({}),
            false,
            &AtomicBool::new(false),
            Arc::default(),
        );
        assert!(o.ok, "{look}: {o:?}");
    }
}

/// Invariant: with MurmelCraft's command line named (`MURMEL_CLI`, the
/// standalone chat window's case), the hub starts `murmel mcp` headless
/// for the project when no window is open, offers its tools as
/// `murmel.*` without the chat's own, with MurmelCraft's kinds, and runs
/// a read-only one. Skipped without it (CI builds no `murmel` for this
/// crate's tests); run it by hand after a change of the hub or of
/// `murmel mcp`.
#[test]
fn murmelcraft_runs_under_the_hub_when_named() {
    if std::env::var_os("MURMEL_CLI").is_none() {
        eprintln!("MURMEL_CLI not set: MurmelCraft's server is not tried");
        return;
    }
    let home = std::env::temp_dir().join(format!("murmel-hub-mc-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let mut hub = murmel_chat::hub::Hub {
        murmel: true,
        ..Default::default()
    };
    hub.ensure(&home, &home.join(".state"));
    let s = hub.servers.iter().find(|s| s.prefix == "murmel").unwrap();
    assert_eq!(s.live, murmel_chat::hub::window_open());
    let infos = tool_infos(&hub.servers);
    let murmel: Vec<_> = infos
        .iter()
        .filter(|t| t.name.starts_with("murmel."))
        .collect();
    assert!(murmel.len() > 100, "{}", murmel.len());
    assert!(murmel.iter().all(|t| !t.name.starts_with("murmel.chat.")));
    let close = murmel
        .iter()
        .find(|t| t.name == "murmel.mesh.close")
        .unwrap();
    assert_eq!(close.kind, Some(Kind::Overwrite));
    assert!(murmel.iter().any(|t| t.name == "murmel.view.fit" && t.core));
    let (s, name) = hub.route("murmel.diag.codes").unwrap();
    let o = s.call(
        &name,
        serde_json::json!({}),
        false,
        &AtomicBool::new(false),
        Arc::default(),
    );
    assert!(o.ok, "{o:?}");
    let _ = std::fs::remove_dir_all(&home);
}
