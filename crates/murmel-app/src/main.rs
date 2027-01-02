//! MurmelCraft, the desktop mesh viewer of KoflCraft and FoehnCraft.
//!
//! `murmelcraft --spacemouse-probe` opens the guided SpaceMouse probe
//! instead (crates/murmel-app/src/probe_window.rs).
//!
//! `murmelcraft [MESH]` opens the window, optionally with a mesh: a
//! `.vtu` file or an OpenFOAM case, `constant` or `polyMesh` folder, or
//! with a session file (`.murmel`). While agents are allowed (Settings),
//! `murmel mcp --live` drives the window.

// Windows: a release build is a window program, so starting it from the
// Explorer opens no console window beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(test)]
mod a11y_tests;
mod agents;
mod app;
mod beside;
mod blocking_edit;
mod blocking_panel;
mod burrow;
mod busy;
#[cfg(test)]
mod busy_pictures;
mod charts;
mod chat_panel;
mod clip_handle;
mod color_edit;
mod commands;
mod convert;
mod cube;
mod defaults;
mod derived;
mod devices;
mod edges;
mod export_dialog;
mod export_look_ui;
mod extracts;
mod field;
mod flat_panel;
mod flow_space_step;
mod focus;
mod foehn_rows;
mod gas_window;
mod heal_step;
mod help_panel;
mod i18n;
mod import;
mod lines_step;
mod measure;
mod menus;
mod mesh_surface;
mod movie_dialog;
mod opening;
mod openings;
mod own_bars;
mod palette;
mod panels;
mod parcels;
mod particles_panel;
mod patching;
mod player;
mod porous_grading_panel;
mod porous_housing_panel;
mod porous_panel;
#[cfg(test)]
mod porous_pictures;
mod prepare;
mod print;
mod probe_history;
mod probe_window;
mod puck;
mod quality;
#[cfg(test)]
mod readme_pictures;
mod regions;
mod render_panel;
mod ride;
#[cfg(test)]
mod ride_pictures;
mod route;
mod route_file;
mod route_record;
mod run_monitor;
mod shortcuts;
mod sides;
mod stream_handle;
mod streams;
mod style;
mod tips;
#[cfg(test)]
mod tree_pictures;
mod tree_ui;
mod tricks;
mod units;
mod viewport;
mod zones_ui;

use std::path::PathBuf;

fn main() -> eframe::Result {
    // Claude Code starts the chat's relay as this program (docs/chat.md):
    // it serves MCP on stdin and stdout and never opens a window
    if let Some(code) = murmel_chat::relay::run_if_asked() {
        std::process::exit(code);
    }
    let open = std::env::args_os().nth(1).map(PathBuf::from);
    if open.as_deref() == Some(std::path::Path::new("--spacemouse-probe")) {
        return probe_window();
    }
    let mut viewport = egui::ViewportBuilder::default();
    if let Some((width, height, rgba)) = style::logo_rgba(256) {
        viewport = viewport.with_icon(egui::IconData {
            rgba,
            width,
            height,
        });
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title("MurmelCraft")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            .with_drag_and_drop(true),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "MurmelCraft",
        options,
        Box::new(|cc| {
            let app = app::MurmelApp::new(cc, open)?;
            Ok(Box::new(app))
        }),
    )
}

/// `murmelcraft --spacemouse-probe`: the guided SpaceMouse probe.
fn probe_window() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MurmelCraft SpaceMouse probe")
            .with_inner_size([560.0, 820.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "MurmelCraft SpaceMouse probe",
        options,
        Box::new(|cc| Ok(Box::new(probe_window::ProbeApp::new(cc)?))),
    )
}
