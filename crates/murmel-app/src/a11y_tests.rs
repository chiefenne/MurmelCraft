//! Accessibility of the real window, driven headless through egui_kittest
//! (MIT or Apache-2.0, a test-only dependency): the AccessKit tree a
//! screen reader sees, and the keyboard focus.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{AccessKitNode, NodeT as _, Queryable as _};

use crate::app::MurmelApp;
use crate::porous_grading_panel::Part;
use serde_json::json;

fn channel() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/channel/foehncraft.vtu")
}

/// The window at 1440 × 900 with the channel open; settings are never
/// written (no config folder).
fn harness() -> Harness<'static, MurmelApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app.open_path(channel());
            app
        });
    h.run_steps(3);
    h
}

/// Whether a text holds a Lucide glyph (Unicode private use area), which
/// a screen reader reads as an unknown character.
fn has_glyph(s: &str) -> bool {
    s.chars().any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
}

/// The name of the pane a node is in.
fn pane_of(node: &AccessKitNode<'_>) -> Option<String> {
    std::iter::successors(Some(*node), |n| n.parent())
        .find(|n| n.role() == Role::Pane)
        .and_then(|n| n.label())
}

/// Whether some node of the tree has the name `name`.
fn named(h: &Harness<'_, MurmelApp>, name: &str) -> bool {
    h.root()
        .children_recursive()
        .any(|n| n.accesskit_node().label().as_deref() == Some(name))
}

/// Click `entry` in the + menu of the tree's `section` (the maintainer's
/// card of 2026-12-08: the adds live behind the headers' +).
fn add_from(h: &mut Harness<'_, MurmelApp>, section: &str, entry: &str) {
    h.get_by_label(&format!("Add to {section}")).click();
    h.run_steps(2);
    h.get_by_label(entry).click();
}

/// Whether the + menu of `section` offers `entry`; the menu is closed
/// again after.
fn offers(h: &mut Harness<'_, MurmelApp>, section: &str, entry: &str) -> bool {
    h.get_by_label(&format!("Add to {section}")).click();
    h.run_steps(2);
    let there = named(h, entry);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    there
}

fn focused_pane(h: &Harness<'_, MurmelApp>) -> Option<String> {
    h.root()
        .children_recursive()
        .map(|n| n.accesskit_node())
        .find(|n| n.is_focused())
        .and_then(|n| pane_of(&n))
}

/// Every problem of the tree: a control without a name (kittest's
/// check), a name or value with an icon glyph, a pane without a name.
fn problems(h: &Harness<'_, MurmelApp>) -> Vec<String> {
    let mut out = h.unnamed_widgets();
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        for text in [a.label(), a.value()].into_iter().flatten() {
            if has_glyph(&text) {
                out.push(format!("{:?} {text:?} holds an icon glyph", a.role()));
            }
        }
        if a.role() == Role::Pane && a.label().is_none_or(|l| l.trim().is_empty()) {
            out.push(format!("pane at {:?} has no name", a.raw_bounds()));
        }
    }
    out
}

/// Invariant: every control of the window, the settings window and the
/// command palette has an accessible name without icon glyphs, and
/// every pane has a name (AGENTS.md, AccessKit). Breaks when a widget
/// is added without a name or with its glyph in the name; the key test
/// only checks that names are translated, not that widgets have them.
#[test]
fn every_control_has_a_clean_name() {
    let mut h = harness();
    assert_eq!(problems(&h), Vec::<String>::new(), "main window");
    // The names a screen reader needs to tell rows and values apart.
    h.get_by_label("Render mode: Shaded with edges");
    assert!(named(&h, "Cells: 776"), "property row");
    h.get_by_label("fluid, 776 cells");
    h.get_by_label("Theme: Dark");
    // The maintainer's ask of 2027-01-01: Import is next to Open.
    let (open, import) = (
        h.get_by_label("Open").rect(),
        h.get_by_label("Import").rect(),
    );
    assert!(
        (0.0..20.0).contains(&(import.left() - open.right())) && import.top() == open.top(),
        "Open {open:?}, Import {import:?}"
    );
    // A patch selected, the clip on and the quality colouring: more
    // rows, the clip group and the quality legend.
    h.state_mut()
        .call("select.item", serde_json::json!({"item": "patch:inlet"}));
    h.state_mut()
        .call("clip.set", serde_json::json!({"axis": "x"}));
    h.state_mut()
        .call("display.color_by", serde_json::json!({"by": "quality"}));
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "patch, clip, quality");
    h.get_by_label("Clip mode: Crinkle");
    // A second clip plane: both rows are named, the current one says so.
    h.state_mut()
        .call("clip.set", serde_json::json!({"new": true, "axis": "y"}));
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "two clip planes");
    assert!(named(&h, "Clip 1: X · Crinkle"), "first plane");
    let names: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.starts_with("Clip 2"))
        .collect();
    assert!(
        names.iter().any(|l| l.ends_with("Y · Crinkle, current")),
        "current plane: {names:?}"
    );
    assert!(named(&h, "Add clip plane (Alt + C)"), "add button");
    // A saved view (Ctrl + B names it in the person's language), and its
    // name field while it is renamed.
    h.state_mut().save_view();
    h.run_steps(2);
    assert!(named(&h, "Saved view View 1"), "saved view row");
    assert!(named(&h, "Save view (Ctrl + B)"), "save view button");
    h.state_mut().view_edit = Some(("View 1".into(), "View 1".into()));
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "saved views");
    assert!(named(&h, "New name for View 1"), "rename field");
    h.state_mut().view_edit = None;
    h.state_mut().settings_open = true;
    h.state_mut().shortcuts_open = true;
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "settings and shortcuts");
    h.state_mut().open_palette(String::new());
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "palette");
    // An error in the status bar: its alert glyph stays out of the name.
    h.state_mut().palette = None;
    h.state_mut().error = Some(murmel_tools::Diagnostic::new("MESH001", "test"));
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "status error");
}

/// Invariant: the properties are hidden in a new window, stay hidden
/// when a mesh opens and an item is selected, and show and hide with the
/// i button of the toolbar. Breaks when the panel starts shown or
/// something other than the person opens it; the other window tests
/// switch the panel on themselves.
#[test]
fn properties_show_only_when_asked() {
    // The pane, not the button of the same name.
    let pane = |h: &Harness<'_, MurmelApp>| {
        h.root().children_recursive().any(|n| {
            let a = n.accesskit_node();
            a.role() == Role::Pane && a.label().as_deref() == Some("Properties")
        })
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(2);
    assert!(!pane(&h), "hidden at the start");
    h.state_mut().open_path(channel());
    h.run_steps(3);
    assert!(h.state().session.mesh.is_some());
    assert!(!pane(&h), "hidden after opening");
    h.state_mut()
        .call("select.item", json!({"item": "patch:inlet"}));
    h.run_steps(2);
    assert!(!pane(&h), "hidden after selecting");
    for shown in [true, false] {
        h.get_by_role_and_label(Role::Button, "Properties").click();
        h.run_steps(2);
        assert_eq!(pane(&h), shown, "the i button");
    }
}

/// Invariant: F6 visits title bar, toolbar, model tree, viewport,
/// properties and status bar in this order and wraps round, Shift + F6
/// goes back, and a hidden panel is skipped. Breaks when a region's
/// first widget is not offered or the order changes; the unit test in
/// focus.rs checks the order without egui's focus.
#[test]
fn f6_visits_every_region() {
    let mut h = harness();
    let order = [
        "Title bar",
        "Toolbar",
        "Model tree",
        "Viewport",
        "Properties",
        "Status bar",
        "Title bar",
    ];
    for want in order {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
        assert_eq!(focused_pane(&h).as_deref(), Some(want));
    }
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F6);
    h.run_steps(2);
    assert_eq!(focused_pane(&h).as_deref(), Some("Status bar"));
    assert!(h.state().focus.visible, "the ring shows after F6");
    h.state_mut().show_tree = false;
    h.run_steps(2);
    for want in ["Title bar", "Toolbar", "Viewport"] {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
        assert_eq!(focused_pane(&h).as_deref(), Some(want));
    }
}

/// Invariant: the arrow keys orbit when the viewport has the focus and
/// after a mouse click on a button, but belong to a widget the keyboard
/// reached (the camera stays). Breaks when the window always or never
/// gives the arrows to the view (the second brings back the pitfall of
/// a clicked button swallowing the keys).
#[test]
fn arrows_orbit_unless_a_widget_has_the_keys() {
    let mut h = harness();
    let yaw = |h: &Harness<'_, MurmelApp>| h.state().session.camera.yaw_deg;
    // The keyboard reaches the toolbar: Left belongs to it.
    for _ in 0..2 {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
    }
    assert_eq!(focused_pane(&h).as_deref(), Some("Toolbar"));
    let before = yaw(&h);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    assert_eq!(yaw(&h), before, "Left went to the toolbar");
    // On to the viewport: Left orbits, and the focus stays.
    for _ in 0..2 {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
    }
    assert_eq!(focused_pane(&h).as_deref(), Some("Viewport"));
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    assert_ne!(yaw(&h), before, "Left orbits in the viewport");
    assert_eq!(focused_pane(&h).as_deref(), Some("Viewport"));
    // A mouse click on a button hides the ring; Left orbits again.
    h.get_by_label("Click picks faces").click();
    h.run_steps(2);
    assert!(!h.state().focus.visible, "a click hides the ring");
    let before = yaw(&h);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    assert_ne!(yaw(&h), before, "Left orbits after a click");
}

/// Drag from `at` by `by` in `steps` frames with the left button.
fn drag(h: &mut Harness<'_, MurmelApp>, at: egui::Pos2, by: egui::Vec2, steps: usize) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(2);
    h.input_mut().events.push(button(at, true));
    h.run();
    for i in 1..=steps {
        let p = at + by * (i as f32 / steps as f32);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.run();
    }
    h.input_mut().events.push(button(at + by, false));
    h.run_steps(2);
}

/// Invariant (V1.0 clip handle): the arrow and the two arcs are drawn
/// with names, dragging the arrow slides the plane without turning it,
/// dragging an arc turns the normal and leaves the pivot on the plane,
/// and each drag is one undo step. Breaks if the handles stop taking the
/// pointer from the viewport's navigation, the drag maps to the wrong
/// tool, or the undo group is not held for the drag; the tool tests run
/// the tools, not the pointer.
#[test]
fn clip_handles_drag_and_undo() {
    use crate::clip_handle::Handle;
    let mut h = harness();
    h.state_mut()
        .call("clip.set", serde_json::json!({"axis": "x"}));
    h.run_steps(3);
    let spot = |h: &Harness<'_, MurmelApp>, k: Handle| {
        *h.state().clip_spots.iter().find(|s| s.handle == k).unwrap()
    };
    let start = *h.state().session.display.clip().unwrap();
    assert_eq!(h.state().clip_spots.len(), 3);

    let s = spot(&h, Handle::Slide);
    let cam = h.state().session.camera.clone();
    drag(&mut h, s.at, s.dir * 40.0, 6);
    let slid = *h.state().session.display.clip().unwrap();
    assert_eq!(slid.normal, start.normal, "a slide does not turn");
    assert!(slid.distance(start.origin).abs() > 1e-6, "the plane moved");
    assert_eq!(h.state().session.camera, cam, "the view did not orbit");
    h.state_mut().call("journal.undo", serde_json::json!({}));
    assert_eq!(
        h.state().session.display.clip().copied(),
        Some(start),
        "one undo step"
    );

    h.run_steps(2);
    for k in [Handle::TiltU, Handle::TiltV] {
        let s = spot(&h, k);
        drag(&mut h, s.at, s.dir * 30.0, 6);
        let tilted = *h.state().session.display.clip().unwrap();
        let cos: f64 = (0..3).map(|i| tilted.normal[i] * start.normal[i]).sum();
        assert!(cos < 0.999, "{k:?} turned the plane: {cos}");
        assert_eq!(h.state().session.camera, cam, "the view did not orbit");
        h.state_mut().call("journal.undo", serde_json::json!({}));
        assert_eq!(
            h.state().session.display.clip().copied(),
            Some(start),
            "{k:?}: one undo step"
        );
        h.run_steps(2);
    }
}

/// Invariant: X, Y and Z switch the clip plane on, over to another axis
/// and off again: the key of the axis it cuts along turns it off, any
/// other key turns it to that axis, and a key held down does so once.
/// Breaks if a second press of the same key leaves the clip on (the
/// maintainer's ask of 2026-12-24) or if the key's repeats switch it on
/// and off; no other test presses these keys twice.
#[test]
fn clip_keys_switch_on_and_off() {
    let mut h = harness();
    // The axis the clip plane cuts along, `None` when nothing is cut.
    let along = |h: &Harness<'_, MurmelApp>| {
        let c = h.state().session.display.active_clip()?;
        c.normal.iter().position(|v| v.abs() > 0.999)
    };
    use egui::Key::{X, Y, Z};
    let presses = [
        (X, Some(0)),
        (X, None),
        (X, Some(0)),
        (Y, Some(1)),
        (Y, None),
        (Z, Some(2)),
        (X, Some(0)),
    ];
    for (n, (key, want)) in presses.into_iter().enumerate() {
        h.key_press(key);
        h.run_steps(2);
        assert_eq!(along(&h), want, "press {n}: {key:?}");
    }
    assert_eq!(h.state().session.display.clips.len(), 1, "one plane");
    // Held down: a press each frame without a release.
    for _ in 0..4 {
        h.key_down(Y);
        h.run_steps(1);
    }
    assert_eq!(along(&h), Some(1), "Y held down");
    h.key_up(Y);
    h.run_steps(1);
    h.key_press(Y);
    h.run_steps(2);
    assert_eq!(along(&h), None, "Y again");
}

/// Invariant (the maintainer's Mac test, 2026-11-24): the tree's
/// right-click Colour… opens a colour window whose controls all have
/// names, and a code typed into its hex field colours the zone through
/// display.set_color. Breaks if the colour entry goes back into the menu
/// (its picker closed with the menu, so a click did nothing) or the
/// window stops calling the tool; the tool tests do not click.
#[test]
fn tree_colour_entry_opens_a_picker() {
    let mut h = harness();
    h.get_by_label("fluid, 776 cells").click_secondary();
    h.run_steps(3);
    h.get_by_label("Colour…").click();
    h.run_steps(3);
    assert!(h.state().color_edit.is_some(), "the window is open");
    assert!(
        h.state().session.display.colors.is_empty(),
        "opening the window changes no colour"
    );
    assert!(named(&h, "Colour of fluid"), "the window has a title");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.get_by_role_and_label(Role::TextInput, "Hex code").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Hex code")
        .type_text("12AB34");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let m = h.state().session.mesh.as_ref().unwrap();
    let zone = murmel_engine::Item::parse("zone:fluid", &m.mesh).unwrap();
    assert_eq!(
        h.state().session.display.colors.get(&zone).map(|c| c.hex()),
        Some("#12AB34".to_string())
    );
    h.get_by_label("Done").click();
    h.run_steps(3);
    assert!(h.state().color_edit.is_none(), "Done closes it");
}

/// Invariant (the maintainer's ask of 2026-12-29): a result opens coloured
/// by its velocity, and in the list Colour by its quantities come first,
/// above solid, patch and the mesh quality. Breaks when a result opens by
/// patch, or the list starts with what is not physics.
#[test]
fn a_result_shows_its_velocity_and_lists_quantities_first() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    h.get_by_label("Colour by: Field: |velocity|").click();
    h.run_steps(3);
    let top = |name: &str| h.get_by_label(name).rect().top();
    assert!(top("Field: pressure") < top("Derived fields…"));
    assert!(top("Derived fields…") < top("Solid colour"));
    assert!(top("Solid colour") < top("Patch role"));
    assert!(top("Patch role") < top("Quality: Skewness"));
}

/// Invariant (the maintainer's cards of 2026-11-30): the window starts
/// coloured by patch, every patch row has a named colour swatch, and a
/// click on it switches the patch's colour off once the double-click time
/// has passed (a hollow swatch, renamed "off"), a second click on again.
/// Breaks if the swatch stops being a button, switches at once (a
/// double-click would then flip it twice) or never; the tools test only
/// runs display.color_switch.
#[test]
fn patch_swatch_click_switches_its_colour() {
    let mut h = harness();
    assert_eq!(
        h.state().session.display.color_by,
        murmel_engine::ColorBy::Patch
    );
    let outlet = {
        let m = h.state().session.mesh.as_ref().unwrap();
        murmel_engine::Item::parse("patch:outlet", &m.mesh).unwrap()
    };
    h.get_by_role_and_label(Role::Button, "Colour of outlet: on")
        .click();
    h.run_steps(2);
    assert!(h.state().swatch_click.is_some(), "waits for a second click");
    assert!(!h.state().session.display.is_color_off(outlet));
    // As if the double-click time had passed.
    let pending = h.state().swatch_click.clone().unwrap();
    h.state_mut().swatch_click = Some((pending.0, pending.1 - 1.0));
    h.run_steps(2);
    assert!(h.state().swatch_click.is_none());
    assert!(h.state().session.display.is_color_off(outlet));
    h.get_by_role_and_label(Role::Button, "Colour of outlet: off")
        .click();
    h.run_steps(1);
    let pending = h.state().swatch_click.clone().unwrap();
    h.state_mut().swatch_click = Some((pending.0, pending.1 - 1.0));
    h.run_steps(2);
    assert!(!h.state().session.display.is_color_off(outlet));
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
}

/// Invariant (the maintainer's Mac test, 2026-11-24): the rotation plane
/// shows while a tilt arc is hovered, and not for the slide arrow or
/// with the pointer away. Breaks if the plane is drawn always, never, or
/// for the arrow; the drag test only checks what the drag does.
#[test]
fn rotation_plane_shows_on_hover() {
    use crate::clip_handle::Handle;
    let mut h = harness();
    h.state_mut()
        .call("clip.set", serde_json::json!({"axis": "x"}));
    h.run_steps(3);
    let spot = |h: &Harness<'_, MurmelApp>, k: Handle| {
        h.state()
            .clip_spots
            .iter()
            .find(|s| s.handle == k)
            .unwrap()
            .at
    };
    assert_eq!(h.state().rotation_plane, None);
    for (k, want) in [
        (Handle::TiltU, Some(Handle::TiltU)),
        (Handle::Slide, None),
        (Handle::TiltV, Some(Handle::TiltV)),
    ] {
        let at = spot(&h, k);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(3);
        assert_eq!(h.state().rotation_plane, want, "{k:?}");
    }
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(5.0, 450.0)));
    h.run_steps(3);
    assert_eq!(h.state().rotation_plane, None, "pointer away");
}

/// Invariant (the maintainer's card of 2026-11-25, "neutral arrow,
/// orange + blue"): Settings has a named colour well for the slide arrow
/// and for each tilt arc, and a colour set for the second arc (the tool
/// the well calls) changes that arc in the one theme named. Breaks when
/// a well loses its name or the second arc falls back to the first's
/// colour; the theme test checks the built-in colours.
#[test]
fn handle_colours_in_settings() {
    let mut h = harness();
    h.state_mut().settings_open = true;
    h.run_steps(3);
    for name in [
        "Clip slide arrow",
        "Clip tilt arc, first",
        "Clip tilt arc, second",
    ] {
        assert!(named(&h, name), "{name}");
    }
    let before = h.state().session.tokens.gizmo.clone();
    // No config folder: applied for the session, not saved (SET001).
    let _ = h.state_mut().call_envelope(
        "settings.set_colors",
        serde_json::json!({"gizmo": {"dark": {"tilt2": "#123456"}}}),
    );
    let after = h.state().session.tokens.gizmo.clone();
    assert_eq!(after.dark.tilt2, murmel_engine::Rgb([0x12, 0x34, 0x56]));
    assert_eq!(
        (after.dark.slide, after.dark.tilt),
        (before.dark.slide, before.dark.tilt)
    );
    assert_eq!(after.light, before.light);
}

/// Invariant (export, the maintainer's cards of 2026-11-24): Cmd/Ctrl +
/// Shift + E opens the export window, its controls all have names, and
/// Export… writes the picture through export.image at the chosen size
/// (the viewport at 1x here) with the legend switched off, then says so
/// in the window; the view does not move. Breaks if the key or the window
/// stops calling the tool or a control loses its name; the tool tests do
/// not click.
#[test]
fn export_window_writes_a_picture() {
    let mut h = harness();
    let out = std::env::temp_dir().join(format!("murmel-export-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&out);
    h.state_mut().export.path = Some(out.clone());
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::E,
    );
    h.run_steps(3);
    assert!(h.state().export.open, "the window is open");
    assert!(named(&h, "Export image"), "the window has a title");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.state_mut().export.size = crate::export_dialog::SizeChoice::Scale(1);
    h.run_steps(2);
    h.get_by_label("Colour legend").click();
    h.run_steps(2);
    assert!(!h.state().export.legend);
    let camera = h.state().session.camera.clone();
    h.get_by_label("Export…").click();
    h.run_steps(3);
    let (w, hh, _) = murmel_render::read_png(&out).unwrap();
    let [vw, vh] = h.state().session.viewport;
    assert_eq!((w, hh), (vw.round() as u32, vh.round() as u32));
    let last = h.state().export.last.clone().unwrap_or_default();
    assert!(last.starts_with("Saved murmel-export-"), "{last}");
    assert_eq!(h.state().session.camera, camera);
    let _ = std::fs::remove_file(&out);
}

/// Invariant (export look, the maintainer's cards of 2026-12-13): the
/// export window names its Background, Theme and preset controls; a solid
/// background picked in the window reaches the picture's corners; Save
/// preset keeps the window's look under the typed name through
/// export.preset_save, and picking it again fills the window. Breaks if
/// the window stopped sending the background or the preset row lost its
/// call; the tool tests do not click.
#[test]
fn export_window_background_and_presets() {
    let mut h = harness();
    let out = std::env::temp_dir().join(format!("murmel-export-bg-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&out);
    h.state_mut().export.path = Some(out.clone());
    h.state_mut().export.open = true;
    h.run_steps(3);
    for name in ["Background", "Theme", "Preset", "New preset"] {
        assert!(named(&h, name), "{name}");
    }
    {
        let e = &mut h.state_mut().export;
        e.size = crate::export_dialog::SizeChoice::Scale(1);
        e.legend = false;
        e.axes = false;
        e.look.background = murmel_engine::export_look::Background::Solid;
        e.look.color = Some([0, 0, 255]);
    }
    h.run_steps(2);
    assert!(named(&h, "Colour"), "the solid colour's well");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.get_by_label("Export…").click();
    h.run_steps(3);
    let (_, _, img) = murmel_render::read_png(&out).unwrap();
    assert_eq!(&img[..4], &[0, 0, 255, 255]);
    h.state_mut().export.preset_name = "Blue".into();
    h.run_steps(2);
    h.get_by_label("Save preset").click();
    h.run_steps(3);
    let kept = h.state().session.export_presets.get("Blue").cloned();
    let kept = kept.expect("the preset is kept for the session");
    assert_eq!(kept["color"], "#0000FF");
    h.state_mut().export.look.background = murmel_engine::export_look::Background::Theme;
    h.state_mut().export.apply(&kept);
    assert_eq!(
        h.state().export.look.background,
        murmel_engine::export_look::Background::Solid
    );
    let _ = std::fs::remove_file(&out);
}

/// Invariant (texts and layout, the maintainer's cards of 2026-12-13):
/// the export window's "Texts and layout" section opens with every
/// control named (title, place, add text, timestamp, legend place, colour
/// bar, triad place, overlay size); a text added there and the timestamp
/// reach export.image's input, and a preset's places come back into the
/// window. Breaks if the section dropped a value on the way to the tool
/// or lost its accessible names; the tool tests do not click.
#[test]
fn export_window_texts_and_layout() {
    use murmel_engine::export_look::{Anchor, Orientation};
    let mut h = harness();
    h.state_mut().export.open = true;
    h.run_steps(3);
    h.get_by_label("Texts and layout").click();
    h.run_steps(3);
    for name in [
        "Title",
        "Title place and size",
        "Add text",
        "Date and time of the export",
        "Legend place",
        "Colour bar",
        "Triad place",
        "Overlay size",
    ] {
        assert!(named(&h, name), "{name}");
    }
    h.get_by_label("Add text").click();
    h.run_steps(3);
    h.get_by_label("Date and time of the export").click();
    h.run_steps(3);
    for name in [
        "Text 1",
        "Text colour",
        "Text opacity",
        "Format",
        "Timestamp place",
    ] {
        assert!(named(&h, name), "{name}");
    }
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.state_mut().export.look.words.texts[0].text = "Re 167 {file}".into();
    let v = h.state().export.input();
    assert_eq!(v["texts"][0]["text"], "Re 167 {file}");
    assert_eq!(v["timestamp"], true);
    assert_eq!(v["legend_at"], "top_left");
    let preset = serde_json::json!({"legend_at": "bottom", "legend_orientation": "horizontal", "axes_at": "top_right"});
    h.state_mut().export.apply(preset.as_object().unwrap());
    let w = &h.state().export.look.words;
    assert_eq!(
        (w.legend_at, w.legend_orientation, w.axes_at),
        (Anchor::Bottom, Orientation::Horizontal, Anchor::TopRight)
    );
    assert_eq!(w.texts.len(), 1, "values the preset leaves out stay");
}

/// Invariant (logo and watermark, the maintainer's cards of 2026-12-13):
/// the export window's "Logo and watermark" section names its controls;
/// with a logo file and a watermark text it shows the logo's place,
/// width and opacity and the watermark's kind, size, colour and opacity;
/// the values reach export.image's input. Breaks if a control lost its
/// name or the section stopped sending a value; the tool tests do not
/// click.
#[test]
fn export_window_logo_and_watermark() {
    let mut h = harness();
    h.state_mut().export.open = true;
    h.run_steps(3);
    h.get_by_label("Logo and watermark").click();
    h.run_steps(3);
    for name in [
        "Logo (PNG or SVG)",
        "Choose…",
        "Watermark text",
        "Logo as watermark",
    ] {
        assert!(named(&h, name), "{name}");
    }
    {
        let w = &mut h.state_mut().export.look.words;
        w.logo = "logo.svg".into();
        w.watermark = "DRAFT {date}".into();
        w.watermark_mode = murmel_engine::export_look::WatermarkMode::Corner;
    }
    h.run_steps(3);
    for name in [
        "Logo place",
        "Logo width",
        "Logo opacity",
        "Watermark",
        "Watermark place",
        "Watermark size",
        "Watermark colour",
        "Watermark opacity",
    ] {
        assert!(named(&h, name), "{name}");
    }
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    let v = h.state().export.input();
    assert_eq!(v["logo"], "logo.svg");
    assert_eq!(v["watermark"], "DRAFT {date}");
    assert_eq!(v["watermark_mode"], "corner");
    assert_eq!(v["logo_at"], "top_right");
}

/// Invariant (print size and supersampling, the maintainer's cards of
/// 2026-12-13): the export window names its Print size and
/// Supersampling pulldowns, offers Landscape for a page, sends both
/// values to export.image, and its pixel note follows the paper (A5 at
/// 300 dpi is 1748 x 2480). Breaks if the window stopped sending them
/// or showed the viewport's pixels for a print size; the tool tests do
/// not click.
#[test]
fn export_window_print_and_supersampling() {
    let mut h = harness();
    h.state_mut().export.open = true;
    h.run_steps(3);
    for name in ["Print size", "Supersampling"] {
        assert!(named(&h, name), "{name}");
    }
    {
        let w = &mut h.state_mut().export.look.words;
        w.paper = Some(murmel_engine::export_look::Paper::A5);
        w.supersample = 2;
    }
    h.run_steps(3);
    assert!(named(&h, "Landscape"));
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    let v = h.state().export.input();
    assert_eq!(v["paper"], "a5");
    assert_eq!(v["supersample"], 2);
    let px = crate::export_dialog::SizeChoice::pixels(&v, h.state().session.viewport).unwrap();
    assert_eq!((px.0, px.1), (1748, 2480));
}

/// Invariant (ray-traced pictures, LQ-08): the export window has the
/// boxes Ray traced and, once it is ticked, Rays per pixel in place of
/// Supersampling; "Export…" makes the picture beside the window, which
/// shows how far it is with Stop; Stop leaves no file, and left alone
/// the picture is there and the window says so. Breaks when the picture
/// is made on the window's own thread (no Stop to click), or when Stop
/// is not carried on. The tool test has no window.
#[test]
fn export_window_ray_traces_beside_the_window() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-traced-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("traced.png");
    h.state_mut().export.open = true;
    h.run_steps(3);
    assert!(named(&h, "Supersampling") && !named(&h, "Rays per pixel"));
    h.get_by_label("Ray traced").click();
    h.run_steps(3);
    assert!(named(&h, "Rays per pixel") && !named(&h, "Supersampling"));
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    {
        let e = &mut h.state_mut().export;
        e.path = Some(path.clone());
        e.size = crate::export_dialog::SizeChoice::Custom;
        e.custom = [96, 64];
        e.look.words.rays = 4096;
    }
    h.run_steps(2);
    let ends = |h: &mut Harness<'_, MurmelApp>| {
        let start = std::time::Instant::now();
        while h.state().picture_job.is_some() {
            assert!(start.elapsed().as_secs() < 60, "the picture never ended");
            std::thread::sleep(std::time::Duration::from_millis(20));
            h.run_steps(1);
        }
        h.state().export.last.clone().unwrap_or_default()
    };
    h.get_by_label("Export…").click();
    h.run_steps(2);
    assert!(h.state().picture_job.is_some(), "made beside the window");
    h.get_by_label("Stop").click();
    h.run_steps(1);
    assert_eq!(ends(&mut h), "the picture was stopped; nothing was written");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

    h.state_mut().export.look.words.rays = 1;
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(2);
    assert_eq!(ends(&mut h), "Saved traced.png, 96 × 64 pixels");
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (file types and restore view, the maintainer's cards of
/// 2026-12-13): the export window names File type, JPEG quality (for a
/// JPEG only) and the recipe box; "Export…" writes the type picked with
/// its quality; Restore view from picture brings the camera of that
/// picture back and opens the window with its look. Breaks if the window
/// dropped the type or quality, or the restore left the camera or the
/// look; the tool tests do not click.
#[test]
fn export_window_file_types_and_restore() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-export-types-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    h.state_mut().export.open = true;
    h.run_steps(3);
    assert!(named(&h, "File type"));
    assert!(named(
        &h,
        "Keep the recipe in the file (to restore the view)"
    ));
    assert!(!named(&h, "JPEG quality"));
    {
        let e = &mut h.state_mut().export;
        e.look.words.format = murmel_engine::export_look::FileFormat::Jpeg;
        e.look.words.jpeg_quality = 70;
        e.look.words.title = "Restored".into();
        e.size = crate::export_dialog::SizeChoice::Custom;
        e.custom = [96, 64];
        e.path = Some(dir.join("view"));
    }
    h.run_steps(3);
    assert!(named(&h, "JPEG quality"));
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    let v = h.state().export.input();
    assert_eq!(
        (v["format"].clone(), v["jpeg_quality"].clone()),
        (serde_json::json!("jpeg"), serde_json::json!(70))
    );
    let camera = h.state().session.camera.clone();
    h.get_by_label("Export…").click();
    h.run_steps(3);
    let jpg = dir.join("view.jpg");
    assert!(jpg.exists(), "{:?}", h.state().export.last);

    // Somewhere else, with another look; then restore.
    let moved = serde_json::json!({"yaw_deg": 80.0, "pitch_deg": -10.0, "distance": 1.0});
    assert!(h.state_mut().call("view.set_camera", moved).is_some());
    {
        let e = &mut h.state_mut().export;
        e.open = false;
        e.look.words.title = String::new();
        e.restore_from = Some(jpg);
    }
    h.state_mut().restore_view_dialog();
    h.run_steps(3);
    let st = h.state();
    assert!(st.export.open);
    assert_eq!(st.export.look.words.title, "Restored");
    assert_eq!(st.export.look.words.jpeg_quality, 70);
    assert_eq!(st.session.camera.yaw_deg, camera.yaw_deg);
    assert_eq!(st.session.camera.distance, camera.distance);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (preview and quick commands, the maintainer's cards of
/// 2026-12-13, "Frame guide + thumbnail" and "Both commands"): the open
/// export window shows a thumbnail with the picture's aspect;
/// Ctrl+Alt+E writes the last picture again beside it (name-2, never
/// over it); Ctrl+Alt+C copies the view with the window's look at the
/// picture's size; the shortcuts run the commands. Breaks if the
/// thumbnail never drew, Export again overwrote the file, or a command
/// lost its key; the tool test checks the pixels.
#[test]
fn export_preview_and_quick_commands() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-export-quick-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    {
        let e = &mut h.state_mut().export;
        e.open = true;
        e.size = crate::export_dialog::SizeChoice::Custom;
        e.custom = [120, 60];
        e.path = Some(dir.join("quick.png"));
    }
    h.run_steps(4);
    let t = h.state().export.preview.clone().expect("a thumbnail");
    let [tw, th] = t.size();
    assert!((tw as f32 / th as f32 - 2.0).abs() < 0.05, "{tw} x {th}");
    assert!(named(&h, "Preview"));
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.get_by_label("Export…").click();
    h.run_steps(3);
    assert!(dir.join("quick.png").exists());
    let first = std::fs::metadata(dir.join("quick.png"))
        .unwrap()
        .modified()
        .unwrap();
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
        egui::Key::E,
    );
    h.run_steps(3);
    assert!(
        dir.join("quick-2.png").exists(),
        "{:?}",
        h.state().export.last
    );
    assert_eq!(
        std::fs::metadata(dir.join("quick.png"))
            .unwrap()
            .modified()
            .unwrap(),
        first
    );
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
        egui::Key::C,
    );
    h.run_steps(3);
    let last = h.state().export.last.clone().unwrap_or_default();
    assert!(last.contains("120") && last.contains("60"), "{last}");
    assert_eq!(
        crate::export_dialog::free_path(&dir.join("quick-2.png")),
        dir.join("quick-3.png")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: Ctrl + Shift + M opens the movie window with every control
/// named; "Export…" makes the movie on its own thread while the window
/// stays live, shows the result when it is done, and leaves the view as
/// it was. Breaks when the window blocks, loses the result or moves the
/// camera; the tool tests check the frames.
#[test]
fn movie_window_makes_frames() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-movie-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().movie.path = Some(dir.clone());
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::M,
    );
    h.run_steps(3);
    assert!(h.state().movie.open, "the window is open");
    assert!(named(&h, "Export movie"), "the window has a title");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    {
        let m = &mut h.state_mut().movie;
        m.format = murmel_tools::movie::Format::Png;
        m.size = crate::export_dialog::SizeChoice::Custom;
        m.custom = [64, 40];
        m.seconds = 0.5;
        m.fps = 24;
    }
    h.run_steps(2);
    let camera = h.state().session.camera.clone();
    h.get_by_label("Export…").click();
    h.run_steps(2);
    let start = std::time::Instant::now();
    while h.state().movie_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the movie never ended");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    let last = h.state().movie.last.clone().unwrap_or_default();
    assert_eq!(
        last,
        format!(
            "Saved {}, 12 frames",
            dir.file_name().unwrap().to_string_lossy()
        )
    );
    assert!(dir.join("frame-00012.png").exists());
    assert_eq!(h.state().session.camera, camera);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A click at `at` with `mods` held (no movement, so not a drag).
fn click(h: &mut Harness<'_, MurmelApp>, at: egui::Pos2, mods: egui::Modifiers) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: mods,
    };
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(mods));
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(2);
    h.input_mut().events.push(button(true));
    h.run();
    h.input_mut().events.push(button(false));
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

/// A click at `at` with `mods` held until after the button is let go
/// (pressed and let go one frame apart: a frame is a quarter second here,
/// and held longer it is no click), so the click itself sees them.
fn click_holding(h: &mut Harness<'_, MurmelApp>, at: egui::Pos2, mods: egui::Modifiers) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: mods,
    };
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(mods));
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(1);
    h.input_mut().events.push(button(true));
    h.run_steps(1);
    h.input_mut().events.push(button(false));
    h.run_steps(1);
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

/// Invariant (measuring, decided 2026-11-24): M starts the measure mode,
/// two clicks on the mesh add one distance from snapped points (Alt
/// takes the plain surface point), the label drawn for it selects it on
/// a click, Esc stops the mode, and Shift + P with a click places a probe
/// in the cell under the pointer. Breaks if a click in the mode picks
/// instead of measuring, Esc clears the selection instead of stopping,
/// or labels stop selecting; the tool tests never click.
#[test]
fn measure_mode_clicks() {
    use murmel_engine::{Item, SnapKind};
    let mut h = harness();
    h.key_press(egui::Key::M);
    h.run_steps(2);
    assert_eq!(
        h.state().measuring.as_ref().map(|m| m.mode),
        Some(crate::measure::Mode::Distance)
    );
    let c = h.state().viewport_rect.center();
    click(&mut h, c, egui::Modifiers::NONE);
    assert_eq!(h.state().measuring.as_ref().unwrap().points.len(), 1);
    assert!(h.state().session.display.measurements.is_empty());
    click(&mut h, c + egui::vec2(60.0, 25.0), egui::Modifiers::ALT);
    let d = &h.state().session.display;
    assert_eq!(d.measurements.len(), 1, "two clicks, one distance");
    let pts = &d.measurements[0].points;
    assert_ne!(pts[0].snap, SnapKind::Typed);
    assert_eq!(pts[1].snap, SnapKind::Surface, "Alt: no snapping");
    assert!(d.selection.is_empty(), "measuring clicks do not pick");
    assert!(h.state().measuring.as_ref().unwrap().points.is_empty());

    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().measuring.is_none(), "Esc stops measuring");
    let label = h
        .state()
        .measure_labels
        .iter()
        .find(|l| l.item == Item::Measure(1))
        .map(|l| l.rect.center())
        .expect("the distance has a label");
    click(&mut h, label, egui::Modifiers::NONE);
    assert_eq!(h.state().session.display.selection, [Item::Measure(1)]);

    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::P);
    h.run_steps(2);
    click(&mut h, c, egui::Modifiers::NONE);
    let probes = &h.state().session.display.probes;
    assert_eq!(probes.len(), 1);
    assert!(probes[0].at.cell.is_some(), "the cell under the pointer");
    let row = h.root().children_recursive().find_map(|n| {
        n.accesskit_node()
            .label()
            .filter(|l| l.starts_with("Distance 1: ") && l.ends_with(" m"))
    });
    assert!(
        row.is_some(),
        "the tree row names the distance and its value"
    );
}

/// Invariant (stage 1 of field results): a FoehnCraft result coloured
/// by a field shows the legend at the right edge with a named settings
/// button and a described colour bar, every control of its settings
/// menu has a clean name, and the menu's controls call field.style
/// (banded colouring and contour lines here) and stay open for the next
/// change. Breaks when the legend or a menu control loses its name, or
/// the menu stops calling the tool; the tool tests do not click.
#[test]
fn field_legend_and_settings() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "field legend");
    let bar: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.starts_with("Colour bar of pressure, from "))
        .collect();
    assert_eq!(bar.len(), 1, "{bar:?}");
    h.get_by_label("Field settings: pressure").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "field settings menu");
    h.get_by_label("Banded").click();
    h.run_steps(3);
    h.get_by_label("Contour lines").click();
    h.run_steps(3);
    let st = h.state().session.field_style();
    assert_eq!(st.mode, murmel_engine::FieldMode::Banded);
    assert!(st.lines);
    assert!(named(&h, "Bands"), "the menu stays open with the bands");
    assert_eq!(problems(&h), Vec::<String>::new(), "banded with lines");
}

/// Invariant (stage 2 of field results, the maintainer's cards of
/// 2026-11-24): the tree's "Add slice" adds a slice that takes the clip
/// planes' handles (a drag of the arrow slides it, one undo step), the
/// geometry turns into its faint outline with a named "Look: outline"
/// button that brings the faces back and an eye that hides it while the
/// results stay, a click on the colour bar adds an
/// iso-surface of the field shown at that height, and with that
/// iso-surface selected a second click moves it instead of adding one;
/// every control and row keeps a clean name. Breaks if the handles stay
/// on clip planes only, the bar stops taking clicks, or a row loses its
/// name; the tool tests do not click.
#[test]
fn slices_and_iso_surfaces_in_the_window() {
    use crate::clip_handle::{Handle, Target};
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    h.run_steps(3);
    add_from(&mut h, "Slices and surfaces", "Add slice (Alt + S)");
    h.run_steps(3);
    assert_eq!(h.state().session.display.slices.len(), 1);
    assert!(h.state().session.display.see_through(), "see-through");
    assert_eq!(problems(&h), Vec::<String>::new(), "a slice");
    assert!(named(&h, "Slice 1: X"), "slice row");

    // The slice carries the handles; the arrow slides it.
    assert!(matches!(
        h.state().handle_target(),
        Some((Target::Slice(0), _))
    ));
    assert_eq!(h.state().clip_spots.len(), 3);
    let start = h.state().session.display.slices[0];
    let s = *h
        .state()
        .clip_spots
        .iter()
        .find(|s| s.handle == Handle::Slide)
        .unwrap();
    drag(&mut h, s.at, s.dir * 40.0, 6);
    let slid = h.state().session.display.slices[0];
    assert_eq!(slid.normal, start.normal, "a slide does not turn");
    assert!(slid.plane().distance(start.origin).abs() > 1e-6, "it moved");
    h.state_mut().call("journal.undo", serde_json::json!({}));
    assert_eq!(h.state().session.display.slices[0], start, "one undo step");
    h.run_steps(2);

    // A click on the colour bar adds an iso-surface of pressure there.
    let bar = h
        .root()
        .children_recursive()
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Colour bar of pressure, from "))
        })
        .map(|n| n.rect())
        .expect("the colour bar");
    let x = bar.right() - 12.0 - 8.0;
    click(&mut h, egui::pos2(x, bar.center().y), egui::Modifiers::NONE);
    let isos = h.state().session.display.isos.clone();
    assert_eq!(isos.len(), 1, "one iso-surface");
    assert_eq!(isos[0].field.name, "pressure");
    let (lo, hi) = h.state().session.field_range().unwrap();
    let mid = 0.5 * (lo + hi);
    assert!(
        (isos[0].value - mid).abs() < 0.1 * (hi - lo),
        "{} near the middle {mid}",
        isos[0].value
    );
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "an iso-surface");
    let label = h.state().iso_label(0);
    assert!(label.starts_with("Iso 1: pressure = "), "{label}");

    // Selected, a lower click moves it.
    h.get_by_label(&label).click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Iso(0)]
    );
    click(
        &mut h,
        egui::pos2(x, bar.bottom() - 20.0),
        egui::Modifiers::NONE,
    );
    let isos = &h.state().session.display.isos;
    assert_eq!(isos.len(), 1, "moved, not added");
    assert!(isos[0].value < mid, "{} moved down", isos[0].value);

    // The geometry's faces come back with one click on its look, and
    // its eye hides it while the iso-surface stays (plan of 2026-12-01).
    h.get_by_label("Look: see-through").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.geometry.look,
        murmel_engine::MeshLook::Faces
    );
    assert!(!h.state().session.display.outline_mesh());
    assert_eq!(problems(&h), Vec::<String>::new(), "mesh faces");
    let file = h
        .state()
        .session
        .mesh
        .as_ref()
        .and_then(|m| m.path.file_name())
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap();
    h.get_by_label(&format!("Hide the geometry {file} (the results stay)"))
        .click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert!(!d.geometry.shown && d.isos.len() == 1);
    assert!(named(&h, "Model") && named(&h, "Results") && named(&h, "Inspect"));
    h.get_by_label(&format!("Show the geometry {file}")).click();
    h.run_steps(3);
    assert!(h.state().session.display.geometry.shown);

    // Surface values (stage 3): the tree's add button paints every
    // patch, and its row is named after them.
    add_from(
        &mut h,
        "Slices and surfaces",
        "Add surface values (Alt + U)",
    );
    h.run_steps(3);
    assert_eq!(h.state().session.display.surfaces.len(), 1);
    assert!(named(&h, "Surface 1: all patches"), "surface values row");
    assert_eq!(problems(&h), Vec::<String>::new(), "surface values");

    // An added geometry (stage 4): the tree offers to add one, and its
    // row's eye hides it.
    assert!(offers(&mut h, "Model", "Add geometry…"), "add geometry");
    let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/stl/cylinder.stl");
    h.state_mut()
        .call("geometry.add", serde_json::json!({ "path": stl }));
    h.run_steps(3);
    assert!(named(&h, "cylinder.stl"), "added geometry row");
    assert_eq!(problems(&h), Vec::<String>::new(), "added geometry");
    h.get_by_label("Hide cylinder.stl").click();
    h.run_steps(3);
    assert!(!h.state().session.display.added[0].shown);

    // A cutout (stage 5): the tree's add button puts a box that cuts the
    // geometries; its tag names what it cuts and a click goes on to the
    // next; its eye turns it off.
    add_from(&mut h, "Model", "Add cutout (Alt + O)");
    h.run_steps(3);
    assert_eq!(h.state().session.display.cutouts.len(), 1);
    assert!(named(&h, "Cutout 1: box"), "cutout row");
    assert_eq!(problems(&h), Vec::<String>::new(), "cutout");
    h.get_by_label("Cuts: geometries").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.cutouts[0].targets,
        murmel_engine::targets::Targets::Results
    );
    h.get_by_label("Hide Cutout 1: box").click();
    h.run_steps(3);
    assert!(!h.state().session.display.cutouts[0].enabled);

    // A datum surface (stage 6): the Results group offers to add one
    // (below the fold of the tree by now, so added by its tool); its row
    // is named after its shape and its eye hides it.
    assert!(
        offers(&mut h, "Slices and surfaces", "Add datum surface (Alt + D)"),
        "add datum"
    );
    h.state_mut()
        .call("datum.set", serde_json::json!({ "new": true }));
    h.run_steps(3);
    assert_eq!(h.state().session.display.datums.len(), 1);
    assert!(named(&h, "Datum 1: sphere"), "datum row");
    assert_eq!(problems(&h), Vec::<String>::new(), "datum");
    h.get_by_label("Hide Datum 1: sphere").click();
    h.run_steps(3);
    assert!(!h.state().session.display.datums[0].enabled);
}

/// Whether some text of the tree reads `text` (a label's text is its
/// value).
fn shows(h: &Harness<'_, MurmelApp>, text: &str) -> bool {
    h.root()
        .children_recursive()
        .any(|n| n.accesskit_node().value().as_deref() == Some(text))
}

/// Invariant (stage 3 of field results, the maintainer's cards of
/// 2026-11-24): the tree's "Add vector arrows" adds arrows of the
/// velocity, which say where they need to go until a slice shows; the
/// row is named after the field and selecting it shows the arrows'
/// Properties; the density and length boxes are named spin buttons that
/// change them through the tool; every control keeps a clean name.
/// Breaks if the add button calls nothing, the row or a box loses its
/// name, or the boxes change the display behind the tools' back; the
/// tool tests do not click.
#[test]
fn vector_arrows_in_the_window() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "speed"}),
    );
    h.run_steps(3);
    add_from(&mut h, "Slices and surfaces", "Add vector arrows (Alt + V)");
    h.run_steps(3);
    let a = h.state().session.display.arrows.clone().expect("arrows");
    assert_eq!(a.field, "velocity");
    assert!(named(&h, "Arrows: velocity"), "arrows row");
    let nowhere = "Add a slice, or put them on the surface, to see them";
    assert!(shows(&h, nowhere), "the hint");
    assert_eq!(problems(&h), Vec::<String>::new(), "arrows without a slice");

    add_from(&mut h, "Slices and surfaces", "Add slice (Alt + S)");
    h.run_steps(3);
    let drawn = h.state().session.mesh.as_ref().unwrap().surface.arrows;
    assert!(drawn > 0, "arrows on the slice");
    assert!(!shows(&h, nowhere), "no hint with a slice");

    // Selected, the Properties show them.
    h.get_by_label("Arrows: velocity").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Arrows]
    );
    assert!(shows(&h, "Vector arrows"), "Properties heading");

    // The density box changes them through arrows.set (one undo step).
    let before = h.state().session.journal.undo.len();
    h.get_by_role_and_label(Role::SpinButton, "Across").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::SpinButton, "Across")
        .type_text("60");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.arrows.as_ref().unwrap().density,
        60
    );
    assert_eq!(h.state().session.journal.undo.len(), before + 1);
    assert!(named(&h, "Scale"), "length factor box");
    // Coloured by their magnitude (the default), with their own colour
    // bar beside the mesh's speed: named, its title a named button.
    assert!(
        named(&h, "Colours of the arrows: |velocity|"),
        "the arrows' colour bar"
    );
    assert!(
        h.root().children_recursive().any(|n| n
            .accesskit_node()
            .label()
            .is_some_and(|l| l.starts_with("Colour bar of the arrows: |velocity| from "))),
        "the bar itself"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "arrows on a slice");
}

/// Invariant (the maintainer's cards of 2026-12-09, stage 1): the tree's
/// "Add schlieren image" makes the image of a 2-D result, its row named
/// after its look and its Properties headed "Schlieren image"; the
/// sensitivity box is a named spin button that makes the image again
/// through schlieren.set once the edit lands; the eye hides it and the
/// colouring before comes back. Breaks if the add button calls nothing,
/// the row or the box loses its name, or the box changes the image behind
/// the tools' back; the tool tests do not click.
#[test]
fn schlieren_image_in_the_window() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/shock_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    h.run_steps(3);
    add_from(
        &mut h,
        "Slices and surfaces",
        "Add schlieren image (Alt + K)",
    );
    h.run_steps(3);
    assert!(
        h.state().session.display.schlieren_shown(),
        "made and shown"
    );
    assert!(named(&h, "Schlieren: Exponential"), "the row");
    assert!(
        named(&h, "Field settings: Schlieren · exponential"),
        "the legend title"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "the image");

    h.get_by_label("Schlieren: Exponential").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Schlieren]
    );
    assert!(shows(&h, "Schlieren image"), "Properties heading");

    h.get_by_role_and_label(Role::SpinButton, "Sensitivity")
        .click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::SpinButton, "Sensitivity")
        .type_text("12");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let x = h.state().session.display.schlieren.clone().unwrap();
    assert_eq!(x.image.sensitivity, 12.0);
    assert!(matches!(
        h.state().session.fields().unwrap().maker("schlieren"),
        Some(murmel_engine::derive::Made::Schlieren(i)) if i.sensitivity == 12.0
    ));

    h.get_by_label("Hide Schlieren: Exponential").click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert!(!d.schlieren_shown());
    assert_eq!(d.field.as_ref().map(|f| f.name.as_str()), Some("pressure"));
    assert_eq!(problems(&h), Vec::<String>::new(), "hidden");
}

/// Invariant (the maintainer's cards of 2027-01-01, stage 1): on a
/// two-phase result the tree offers "Add liquid", on another it does not;
/// the row selects it, and Properties then states its volume and pieces;
/// its eye hides it; every control has a clean name. Breaks if the offer
/// shows where no field gives the liquid, the row loses its name, or
/// Properties has no rows for it; the tool tests do not click.
#[test]
fn the_liquid_in_the_window() {
    let mut h = harness();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
    h.state_mut()
        .open_path(fixtures.join("vtkhdf/channel_fields.vtkhdf"));
    h.run_steps(3);
    assert!(!offers(
        &mut h,
        "Slices and surfaces",
        "Add liquid (Alt + W)"
    ));
    h.state_mut().open_path(fixtures.join("two-phase/jet.vtu"));
    h.run_steps(3);
    add_from(&mut h, "Slices and surfaces", "Add liquid (Alt + W)");
    h.run_steps(3);
    let l = h.state().session.display.liquid.clone().unwrap();
    assert!(l.enabled && l.field == "volume_fraction");
    assert_eq!(problems(&h), Vec::<String>::new(), "the liquid");

    h.get_by_role_and_label(Role::Button, "Liquid").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Liquid]
    );
    for text in ["Volume drawn", "Pieces", "Thinner than the cells"] {
        // (the row reads "Volume drawn (m³): …")
        assert!(
            h.root().children_recursive().any(|n| n
                .accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with(text))),
            "{text}"
        );
    }
    assert_eq!(problems(&h), Vec::<String>::new(), "Properties");

    h.get_by_label("Hide Liquid").click();
    h.run_steps(3);
    assert!(!h.state().session.display.liquid_shown());
}

/// Invariant (the maintainer's card 7 of 2027-01-01): "Add fire, smoke
/// or fog…" opens the window; ticking Fire there shows it from the
/// temperature, its controls have clean names, its numbers and the eye of
/// its row go through gas.set, and unticking hides it. Breaks if a
/// control loses its name or changes the picture behind the tools' back;
/// the tool tests do not click.
#[test]
fn fire_and_smoke_in_the_window() {
    let mut h = harness();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
    h.state_mut().open_path(fixtures.join("two-phase/jet.vtu"));
    h.state_mut().call(
        "field.calculate",
        serde_json::json!({"name": "temperature", "formula": "300 + 70000 * x"}),
    );
    h.run_steps(3);
    add_from(&mut h, "Slices and surfaces", "Add fire, smoke or fog…");
    h.run_steps(3);
    assert!(h.state().gas.open && h.state().session.display.gas.is_none());
    h.get_by_role_and_label(Role::CheckBox, "Fire").click();
    h.run_steps(3);
    let fire = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .display
            .gas
            .as_ref()
            .and_then(|g| g.fire.clone())
            .unwrap()
    };
    assert!(fire(&h).enabled && fire(&h).field.name == "temperature");
    // Glow takes the first field there is: none has its name.
    h.get_by_role_and_label(Role::CheckBox, "Glow").click();
    h.run_steps(3);
    for name in [
        "Fire: Field: temperature",
        "Glow: Colour",
        "From",
        "Steepness",
    ] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name}");
    }
    assert_eq!(problems(&h), Vec::<String>::new(), "the window");

    h.get_by_role_and_label(Role::CheckBox, "Fire").click();
    h.run_steps(3);
    assert!(!fire(&h).enabled && h.state().session.gas_drawn().is_some());
    h.get_by_label("Hide Fire, smoke and fog").click();
    h.run_steps(3);
    assert!(h.state().session.gas_drawn().is_none());
    h.get_by_role_and_label(Role::Button, "Fire, smoke and fog")
        .click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Gas]
    );
    // The status line names it, not the mesh, once the import's notice
    // is gone.
    h.state_mut().notice = None;
    h.run_steps(2);
    let status = (h.root().children_recursive())
        .find(|n| n.accesskit_node().role() == Role::Status)
        .and_then(|n| n.accesskit_node().label())
        .unwrap();
    assert!(status.contains("Selected Fire, smoke and fog"), "{status}");
    assert_eq!(problems(&h), Vec::<String>::new(), "Properties");
}

/// Invariant (the maintainer's cards 6 and 7 of 2026-12-09, stage 2):
/// on a 3-D result "Add schlieren image" makes the image along the line
/// of sight, its named "Line of sight" box ticked and the view
/// orthographic; unticking it calls schlieren.set, and the perspective
/// view the window had comes back. Breaks if the box loses its name,
/// changes the image behind the tools' back, or the projection is lost;
/// the tool tests do not click.
#[test]
fn schlieren_line_of_sight_in_the_window() {
    use murmel_engine::camera::Projection;
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/blast_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "view.set_camera",
        serde_json::json!({"projection": "perspective"}),
    );
    h.run_steps(3);
    add_from(
        &mut h,
        "Slices and surfaces",
        "Add schlieren image (Alt + K)",
    );
    h.run_steps(3);
    assert!(h.state().session.sight_shown(), "along the line of sight");
    assert_eq!(
        h.state().session.camera.projection,
        Projection::Orthographic
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "the image");

    h.get_by_role_and_label(Role::CheckBox, "Line of sight")
        .click();
    h.run_steps(3);
    let s = &h.state().session;
    assert!(
        s.display.schlieren_shown() && !s.sight_shown(),
        "on the planes"
    );
    assert_eq!(s.camera.projection, Projection::Perspective);
    assert_eq!(problems(&h), Vec::<String>::new(), "on the planes");
}

/// Invariant (stage 4 of field results, the maintainer's cards of
/// 2026-11-24): the tree's "Add streamlines" menu adds a set from a seed
/// line, named after its field and seeds, with its own named colour bar
/// while the mesh is not coloured by the same field; the seed line's end
/// dot drags through `stream.set` (one undo step, no orbit) and the
/// whole line moves by its middle; the seeds box is a named spin button
/// that changes them through the tool; every control keeps a clean name.
/// Breaks if the menu calls nothing, the handles stop taking the pointer
/// from the navigation or change the seeds behind the tools' back, or a
/// row, box or bar loses its name; the tool tests do not click.
#[test]
fn streamlines_in_the_window() {
    use crate::stream_handle::SeedHandle;
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    // The result opens in its velocity; another field gives the
    // streamlines a bar of their own.
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    add_from(&mut h, "Slices and surfaces", "Add streamlines (Alt + L)");
    h.run_steps(3);
    h.get_by_label("From a line of seeds").click();
    h.run_steps(3);
    let st = h.state().session.display.streams.clone();
    assert_eq!(st.len(), 1, "one set");
    let murmel_engine::Seed::Line { from, to } = st[0].seed else {
        panic!("a seed line: {:?}", st[0].seed)
    };
    assert!(
        named(&h, "Streamlines 1: velocity from a line"),
        "the tree row"
    );
    assert!(
        named(&h, "Colours of the streamlines: |velocity|"),
        "the own colour bar"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "streamlines");

    // The end dot drags the start of the line, one undo step.
    let spot = |h: &Harness<'_, MurmelApp>, k: SeedHandle| {
        h.state()
            .stream_spots
            .iter()
            .find(|s| s.handle == k)
            .map(|s| s.at)
            .unwrap()
    };
    assert_eq!(h.state().stream_spots.len(), 3, "two ends and the middle");
    let cam = h.state().session.camera.clone();
    let before = h.state().session.journal.undo.len();
    let start = spot(&h, SeedHandle::From);
    drag(&mut h, start, egui::vec2(-40.0, 25.0), 6);
    let murmel_engine::Seed::Line {
        from: moved,
        to: same,
    } = h.state().session.display.streams[0].seed
    else {
        panic!("still a line")
    };
    assert_ne!(moved, from, "the start moved");
    assert_eq!(same, to, "the end stayed");
    assert_eq!(h.state().session.camera, cam, "the view did not orbit");
    assert_eq!(h.state().session.journal.undo.len(), before + 1, "one step");
    h.state_mut().call("journal.undo", serde_json::json!({}));
    h.run_steps(2);
    assert_eq!(
        h.state().session.display.streams[0].seed,
        murmel_engine::Seed::Line { from, to }
    );

    // The middle moves both ends by the same step.
    let a = spot(&h, SeedHandle::From);
    let b = spot(&h, SeedHandle::To);
    drag(&mut h, a + (b - a) * 0.3, egui::vec2(0.0, 30.0), 6);
    let murmel_engine::Seed::Line { from: f2, to: t2 } = h.state().session.display.streams[0].seed
    else {
        panic!("still a line")
    };
    let d = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let (da, db) = (d(f2, from), d(t2, to));
    assert!(da.iter().any(|x| x.abs() > 1e-9), "the line moved");
    for k in 0..3 {
        assert!(
            (da[k] - db[k]).abs() < 1e-9,
            "both ends alike: {da:?} {db:?}"
        );
    }
    assert_eq!(h.state().session.camera, cam, "the view did not orbit");

    // The seeds box changes them through stream.set.
    h.get_by_role_and_label(Role::SpinButton, "Seeds").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::SpinButton, "Seeds")
        .type_text("12");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.display.streams[0].count, 12);

    // Coloured like the mesh, the bar is the field legend's: no second.
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "velocity"}),
    );
    h.run_steps(3);
    assert!(
        !named(&h, "Colours of the streamlines: |velocity|"),
        "no second bar"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "streamlines");
}

/// Wait until the mesh read on its own thread has opened (or failed).
fn opened(h: &mut Harness<'_, MurmelApp>) {
    let start = std::time::Instant::now();
    while h.state().opening.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the opening never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(1);
}

/// Hold the next background read until the returned sender sends.
fn hold(h: &mut Harness<'_, MurmelApp>) -> std::sync::mpsc::Sender<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().opening_gate = Some(rx);
    tx
}

/// Invariant: a large mesh (here any, the threshold set to 0) is read on
/// its own thread while the window keeps drawing: the status bar names
/// the opening and offers Cancel with an accessible name, the mesh then
/// opens through `mesh.open` (a session file through `session.load`),
/// Cancel and Esc drop what was read and leave the open mesh as it was,
/// and a mesh that cannot be read reports its code in the status bar.
/// The mesh opens before its files are hashed (the badge is checking) and
/// the badge turns green once the window has taken the digest; a session
/// file's mesh is hashed with the read, so the session loads with its
/// digest. Breaks when the window opens on its own thread without taking
/// the result, when Cancel opens the mesh anyway, when an error of the
/// reader is lost, or when the window never takes the digest; the other
/// window tests open small meshes at once.
#[test]
fn large_meshes_open_in_the_background() {
    let cancel = "Cancel. Stop opening this mesh (Esc)";
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app.background_bytes = 0;
            app
        });
    h.run_steps(2);

    let go = hold(&mut h);
    h.state_mut().open_path(channel());
    h.run_steps(2);
    assert!(h.state().opening.is_some());
    assert!(h.state().session.mesh.is_none());
    assert!(named(&h, cancel), "the status bar offers Cancel");
    let text = h.state().opening_text().unwrap_or_default();
    assert!(text.starts_with("Opening foehncraft.vtu: "), "{text}");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    go.send(()).unwrap();
    opened(&mut h);
    let path = match &h.state().session.mesh {
        Some(m) => m.path.clone(),
        None => panic!("the channel did not open: {:?}", h.state().error),
    };
    let start = std::time::Instant::now();
    while h.state().session.hashing.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the digest never came");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    let m = h.state().session.mesh.as_ref().unwrap();
    assert_eq!(m.digest.len(), 64, "the window took the digest");
    assert_eq!(m.validity, murmel_engine::Validity::Valid);
    assert!(h.state().session.preloaded.is_none());
    assert!(h.state().error.is_none());
    assert!(!named(&h, cancel));

    let other = channel().with_file_name("../box/foehncraft.vtu");
    let go = hold(&mut h);
    h.state_mut().open_path(other.clone());
    h.run_steps(1);
    h.get_by_label(cancel).click();
    h.run_steps(1);
    go.send(()).unwrap();
    opened(&mut h);
    let open = h.state().session.mesh.as_ref().map(|m| m.path.clone());
    assert_eq!(open.as_ref(), Some(&path), "Cancel kept the channel");
    assert!(h.state().error.is_none());

    let go = hold(&mut h);
    h.state_mut().open_path(other);
    h.run_steps(1);
    h.key_press(egui::Key::Escape);
    h.run_steps(1);
    go.send(()).unwrap();
    opened(&mut h);
    let open = h.state().session.mesh.as_ref().map(|m| m.path.clone());
    assert_eq!(open.as_ref(), Some(&path), "Esc kept the channel");

    // A session file's mesh is read first, then the session loads.
    let dir = std::env::temp_dir().join(format!("murmel-bg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("channel.murmel");
    assert!(
        h.state_mut()
            .call("session.save", serde_json::json!({ "path": file }))
            .is_some()
    );
    h.state_mut().call("mesh.close", serde_json::json!({}));
    let go = hold(&mut h);
    h.state_mut().open_path(file.clone());
    h.run_steps(1);
    assert!(
        h.state().opening.is_some(),
        "the session's mesh is read first"
    );
    go.send(()).unwrap();
    opened(&mut h);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert_eq!(
        m.digest.len(),
        64,
        "a session's mesh is hashed with the read"
    );
    assert!(h.state().session.hashing.is_none());
    assert_eq!(h.state().session_path.as_ref(), Some(&file));
    let _ = std::fs::remove_dir_all(&dir);

    h.state_mut()
        .open_path(channel().with_file_name("missing.vtu"));
    opened(&mut h);
    assert_eq!(h.state().error.as_ref().map(|e| e.code), Some("MESH001"));
}

/// The window without a mesh, reading every mesh on a thread.
fn empty_window() -> Harness<'static, MurmelApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.background_bytes = 0;
            app
        });
    h.run_steps(2);
    h
}

/// Run the window for about `seconds` of its own time.
fn wait(h: &mut Harness<'_, MurmelApp>, seconds: f64) {
    let end = h.state().now + seconds;
    while h.state().now < end {
        h.run_steps(1);
    }
}

/// Invariant (the maintainer's cards of 2026-12-25): while a mesh opens
/// into the empty window the large indicator stands in the view with its
/// name, fills without a claim to know the progress, and is gone after
/// the mesh came; Cancel empties the glass, and the message of an opening
/// that failed waits until it is empty. Breaks when the window stops
/// following its work, when a cancelled mesh gets a crown of foam, or
/// when the message is lost.
#[test]
fn the_glass_follows_an_opening() {
    let name = "Opening a mesh. Right-click for a plain ring or the beer glass";
    let mut h = empty_window();
    let go = hold(&mut h);
    h.state_mut().open_path(channel());
    wait(&mut h, 1.5);
    let s = h
        .state()
        .busy
        .shown(h.state().now)
        .expect("the glass shows");
    assert!(!s.known && s.foam < 1.0 && s.red == 0.0, "{s:?}");
    assert!(named(&h, name), "the large glass has a name");
    assert_eq!(problems(&h), Vec::<String>::new());
    go.send(()).unwrap();
    opened(&mut h);
    wait(&mut h, 2.0);
    assert!(h.state().session.mesh.is_some());
    assert_eq!(h.state().busy.shown(h.state().now), None);
    assert!(!named(&h, name));

    h.state_mut().call("mesh.close", serde_json::json!({}));
    let go = hold(&mut h);
    h.state_mut().open_path(channel());
    wait(&mut h, 1.5);
    h.key_press(egui::Key::Escape);
    h.run_steps(1);
    assert!(h.state().busy.draining(h.state().now), "Esc empties it");
    go.send(()).unwrap();
    opened(&mut h);
    wait(&mut h, 2.0);
    assert_eq!(h.state().busy.shown(h.state().now), None);

    let go = hold(&mut h);
    h.state_mut()
        .open_path(channel().with_file_name("missing.vtu"));
    wait(&mut h, 1.5);
    go.send(()).unwrap();
    opened(&mut h);
    assert!(h.state().busy.draining(h.state().now));
    let said = |h: &Harness<'_, MurmelApp>| {
        h.query_all_by(|n| n.label().is_some_and(|l| l.contains("MESH001")))
            .count()
    };
    assert_eq!(said(&h), 0, "the message waits for the glass");
    wait(&mut h, 1.5);
    assert!(said(&h) > 0, "then it shows");
}

/// Invariant (the maintainer's change of 2026-12-25): the plain ring is
/// the default and moves; Settings switches to the beer glass, to a still
/// one and back through `settings.set_busy`. Breaks when a switch loses
/// its tool.
#[test]
fn the_glass_can_be_switched_on() {
    use murmel_engine::settings::{BusySettings, Indicator};
    let mut h = harness();
    let now = |h: &Harness<'_, MurmelApp>| h.state().session.busy;
    assert_eq!(
        now(&h),
        BusySettings {
            indicator: Indicator::Ring,
            motion: true
        }
    );
    h.state_mut().settings_open = true;
    h.run_steps(3);
    h.get_by_label("Beer glass").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Beer glass").click();
    h.run_steps(2);
    assert_eq!(now(&h).indicator, Indicator::Beer);
    h.get_by_label("Moves").click();
    h.run_steps(2);
    assert!(!now(&h).motion);
    h.get_by_label("Plain ring").click();
    h.run_steps(2);
    assert_eq!(now(&h).indicator, Indicator::Ring);
    assert_eq!(problems(&h), Vec::<String>::new(), "Settings");
}

/// Invariant (large-mesh post-processing, stage 1, the maintainer's cards
/// of 2026-11-24): the tree's "Add a box region" adds a box region that
/// shows only the cells it takes, named in the tree with its shape and
/// its cell count; a click on the row selects it so the Properties panel
/// shows the region; its context menu cuts it flat; its eye turns it off
/// and every cell shows again; every control keeps a clean name. Breaks if the region section loses
/// its buttons, the row its name, or the eye stops reaching region.set.
#[test]
fn regions_in_the_window() {
    let mut h = harness();
    let all = {
        let s = &h.state().session;
        s.display.visible_counts(&s.mesh.as_ref().unwrap().mesh).0
    };
    add_from(&mut h, "Regions of interest", "Add a box region (Alt + R)");
    h.run_steps(3);
    assert_eq!(h.state().session.display.regions.len(), 1);
    let shown = {
        let s = &h.state().session;
        s.display.visible_counts(&s.mesh.as_ref().unwrap().mesh).0
    };
    assert!(0 < shown && shown < all, "{shown} of {all} cells show");
    let label = h.state().region_label(0);
    assert!(label.starts_with("Region 1: box · "), "{label}");
    assert!(named(&h, &label), "region row");
    assert_eq!(problems(&h), Vec::<String>::new(), "a region");

    h.get_by_label(&label).click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.selection,
        [murmel_engine::Item::Region(0)]
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "region properties");

    // The context menu cuts it flat; the row says so.
    h.get_by_label(&label).click_secondary();
    h.run_steps(2);
    h.get_by_label("Cut flat along the border").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.regions[0].cut,
        murmel_engine::ClipMode::Flat
    );
    let label = h.state().region_label(0);
    assert!(label.starts_with("Region 1: box, cut flat · "), "{label}");
    assert!(named(&h, &label), "flat region row");
    assert_eq!(problems(&h), Vec::<String>::new(), "a flat region");

    h.get_by_label(&format!("Hide {label}")).click();
    h.run_steps(3);
    assert!(!h.state().session.display.regions[0].enabled);
    let back = {
        let s = &h.state().session;
        s.display.visible_counts(&s.mesh.as_ref().unwrap().mesh).0
    };
    assert_eq!(back, all, "no region on, every cell shows");
}

/// Invariant: a message in the status bar goes away ten seconds after it
/// is first shown, or as soon as a journalled call works, and a new one
/// starts its own time. Breaks when a stale message stays (an agent's
/// SET001 stayed until the next error).
#[test]
fn status_message_expires() {
    let mut h = harness();
    let test = || Some(murmel_tools::Diagnostic::new("SET001", "test"));
    h.state_mut().set_error(test());
    h.run_steps(2);
    let since = h.state().error_since.expect("stamped when first shown");
    assert!(h.state().error.is_some(), "shown at first");
    // As if it had been shown eleven seconds ago.
    h.state_mut().error_since = Some(since - 11.0);
    h.run_steps(1);
    assert!(h.state().error.is_none(), "gone after ten seconds");
    h.state_mut().set_error(test());
    assert!(
        h.state().error_since.is_none(),
        "a new message starts its own time"
    );
    h.state_mut()
        .call("view.zoom", serde_json::json!({"factor": 0.9}));
    assert!(
        h.state().error.is_none(),
        "gone when a journalled call works"
    );
}

/// Invariant (the maintainer's card of 2026-11-24: right-click any value
/// or item to save it as the default; Settings lists and forgets each):
/// a Properties row's context menu keeps its value as the default of new
/// items of its kind through settings.set_default, the item row's menu
/// keeps all its values, and the Settings window lists each default with
/// a named Forget button that forgets it through settings.reset_default;
/// every control keeps a clean name. Breaks when the window offers no
/// way to save a value, or the list cannot forget one.
#[test]
fn defaults_from_the_window() {
    use murmel_engine::defaults::Kind;
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-window-defaults-{}", std::process::id()));
    h.state_mut().session.config_dir = Some(dir.clone());
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    h.state_mut()
        .call("slice.set", serde_json::json!({"axis": "z"}));
    h.state_mut().call(
        "arrows.set",
        serde_json::json!({"density": 60, "length": "equal"}),
    );
    h.state_mut()
        .call("select.item", serde_json::json!({"item": "arrows"}));
    h.run_steps(3);
    // A Properties row is a label, which kittest's label query reads by
    // its text; find it by the name it is read as.
    h.get_by(|n| n.label().as_deref() == Some("Arrows across: 60"))
        .click_secondary();
    h.run_steps(2);
    h.get_by_label("Save Arrows across as your default").click();
    h.run_steps(3);
    let d = &h.state().session.defaults;
    assert_eq!(d.get(Kind::Arrows, "density"), Some(&serde_json::json!(60)));
    assert!(d.get(Kind::Arrows, "length").is_none(), "only that value");
    // The row's menu keeps them all.
    h.get_by_label("Arrows: velocity").click_secondary();
    h.run_steps(2);
    h.get_by_label("Save these settings as your default")
        .click();
    h.run_steps(3);
    let d = &h.state().session.defaults;
    assert_eq!(
        d.get(Kind::Arrows, "length"),
        Some(&serde_json::json!("equal"))
    );
    // The toolbar's render mode keeps the one the window starts in.
    h.state_mut().call(
        "display.render_mode",
        serde_json::json!({"mode": "wireframe"}),
    );
    h.run_steps(2);
    h.get_by_label("Render mode: Wireframe").click_secondary();
    h.run_steps(2);
    h.get_by_label("Save Render mode as your default").click();
    h.run_steps(3);
    let d = &h.state().session.defaults;
    assert_eq!(
        d.get(Kind::View, "render_mode"),
        Some(&serde_json::json!("wireframe"))
    );
    // Settings lists them, each with a named Forget button.
    h.state_mut().settings_open = true;
    h.run_steps(2);
    let forget = "Forget Arrows · Arrows across: 60";
    assert!(named(&h, forget), "the density's row");
    assert_eq!(problems(&h), Vec::<String>::new(), "settings with defaults");
    // The Settings window scrolls on a small screen: a click by AccessKit
    // reaches the button wherever it is.
    h.get_by_label(forget).click_accesskit();
    h.run_steps(3);
    let d = &h.state().session.defaults;
    assert!(d.get(Kind::Arrows, "density").is_none());
    assert!(d.get(Kind::Arrows, "length").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: every character of the English strings has a glyph in
/// the window's fonts (Inter, its Greek subset, Lucide), so no string
/// draws a box in place of a letter (λ₂, ρ_ref, Ω of the derived
/// fields). Breaks when a string uses a sign the bundled subsets leave
/// out.
#[test]
fn every_string_has_its_glyphs() {
    let h = harness();
    let ftl = include_str!("../../../assets/i18n/en/murmel.ftl");
    let font = egui::FontId::proportional(14.0);
    // The check can fail: Inter has no nabla.
    assert!(!h.ctx.fonts_mut(|f| f.has_glyph(&font, '∇')));
    let mut missing: Vec<(String, char)> = Vec::new();
    for line in ftl.lines().filter(|l| !l.trim_start().starts_with('#')) {
        for c in line.chars().filter(|c| !c.is_ascii()) {
            if !h.ctx.fonts_mut(|f| f.has_glyph(&font, c)) {
                missing.push((line.to_string(), c));
            }
        }
    }
    assert_eq!(missing, Vec::new());
}

/// Invariant: the calculator of the Derived fields window computes a
/// typed formula and shows its field, writes a clicked function into
/// the formula, says in the window why a formula is refused, keeps a
/// formula among yours (settings.toml) and lists it with Compute, Show,
/// Remove, Edit and Forget, each named with the formula's name. Breaks
/// when the editor's calls do not reach field.calculate or a refusal is
/// only in the status bar.
#[test]
fn formulas_from_the_window() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-window-calc-{}", std::process::id()));
    h.state_mut().session.config_dir = Some(dir.clone());
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    h.state_mut().open_calculator();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the calculator");
    h.get_by_role_and_label(Role::TextInput, "Name").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Name")
        .type_text("speed2");
    h.run_steps(2);
    h.get_by_label("dot").click();
    h.run_steps(3);
    assert_eq!(h.state().derived.formula, "dot(");
    h.get_by_role_and_label(Role::TextInput, "Formula")
        .type_text("velocity, velocity)");
    h.run_steps(2);
    assert_eq!(h.state().derived.formula, "dot(velocity, velocity)");
    h.get_by_label("Compute the formula").click();
    h.run_steps(3);
    let s = &h.state().session;
    assert!(s.fields().unwrap().formula("speed2").is_some());
    assert_eq!(
        s.display.field.as_ref().map(|c| c.name.as_str()),
        Some("speed2"),
        "computed and shown"
    );
    h.get_by_label("Keep the formula among yours").click();
    h.run_steps(3);
    assert_eq!(h.state().session.formulas.len(), 1);
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert_eq!(st.formulas.len(), 1, "written to settings.toml");
    for n in [
        "Compute again speed2",
        "Show speed2",
        "Remove speed2",
        "Edit speed2",
        "Forget speed2",
    ] {
        let label = n.replacen("Compute again", "Compute", 1);
        assert!(named(&h, &label), "{label}");
    }
    assert_eq!(problems(&h), Vec::<String>::new(), "a formula kept");
    // A refused formula says why, in the window.
    h.state_mut().derived.formula = "velocity *".into();
    h.run_steps(2);
    h.get_by_label("Compute the formula").click();
    h.run_steps(3);
    let why = h.state().derived.error.clone().unwrap_or_default();
    assert!(why.contains("column"), "{why}");
    h.get_by_label(&why);
    // Forgotten: the field stays, offered to keep again; removed: gone.
    h.get_by_label("Forget speed2").click();
    h.run_steps(3);
    assert!(h.state().session.formulas.is_empty());
    assert!(named(&h, "Keep speed2 among your formulas"));
    h.get_by_label("Remove speed2").click();
    h.run_steps(3);
    assert!(h.state().session.fields().unwrap().get("speed2").is_none());
    assert!(!named(&h, "Remove speed2"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: the Derived fields window computes a quantity with one
/// click and shows it, offers Show and Remove for it then, greys a
/// quantity whose input is missing, and a right-click on a reference
/// value keeps it as your default; every control is named. Breaks when
/// the window's calls do not reach `field.derive` or a button loses
/// the quantity in its name.
#[test]
fn derived_fields_from_the_window() {
    use murmel_engine::defaults::Kind;
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-window-derived-{}", std::process::id()));
    h.state_mut().session.config_dir = Some(dir.clone());
    // A mesh without fields: the window says so.
    h.state_mut().open_derived();
    h.run_steps(3);
    h.get_by_label("Open a result with fields to derive more from them.");
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the catalogue");
    assert!(named(&h, "Vorticity, Velocity: velocity"), "input choice");
    h.get_by_label("Compute Vorticity").click();
    h.run_steps(3);
    let s = &h.state().session;
    assert!(s.fields().unwrap().recipe("vorticity").is_some());
    assert_eq!(
        s.display.field.as_ref().map(|c| c.name.as_str()),
        Some("vorticity"),
        "computed and shown"
    );
    assert!(named(&h, "Show Vorticity") && named(&h, "Remove Vorticity"));
    assert_eq!(problems(&h), Vec::<String>::new(), "a field computed");
    // A reference value kept as your default.
    h.get_by_label("Pressure").click();
    h.run_steps(3);
    h.get_by(|n| n.role() == Role::SpinButton && n.label().as_deref() == Some("Density ρ_ref"))
        .click_secondary();
    h.run_steps(2);
    h.get_by_label("Save Reference density as your default")
        .click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.defaults.get(Kind::Reference, "density"),
        Some(&serde_json::json!(1.225))
    );
    // Turbomachinery: the turning zone typed in the window reaches the
    // recipe, and its speed can be kept as your default.
    h.get_by_label("Turbomachinery").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "turbomachinery");
    h.state_mut().derived.rotation.as_mut().unwrap().0.zones[0].rpm = 1500.0;
    h.run_steps(2);
    h.get_by_label("Compute Relative velocity").click();
    h.run_steps(3);
    let r = h
        .state()
        .session
        .fields()
        .unwrap()
        .recipe("relative_velocity")
        .cloned()
        .unwrap_or_else(|| panic!("not computed: {:?}", h.state().error));
    assert_eq!(r.rotation.unwrap().zones[0].rpm, 1500.0);
    h.get_by(|n| {
        n.role() == Role::SpinButton && n.label().as_deref() == Some("Speed of turning zone 1")
    })
    .click_secondary();
    h.run_steps(2);
    h.get_by_label("Save Speed of rotation as your default")
        .click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.defaults.get(Kind::Rotation, "rpm"),
        Some(&serde_json::json!(1500.0))
    );
    // Turbulence and walls: shown with their inputs and walls.
    for g in ["Turbulence", "Wall"] {
        h.get_by_label(g).click();
        h.run_steps(3);
        assert_eq!(problems(&h), Vec::<String>::new(), "{g}");
    }
    h.get_by_label("Vortices").click();
    h.run_steps(3);
    h.get_by_label("Remove Vorticity").click();
    h.run_steps(3);
    assert!(
        h.state()
            .session
            .fields()
            .unwrap()
            .get("vorticity")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: under the Wall group the Derived fields window lists
/// FoehnCraft's own fields; one the result has says so and shows it, one
/// it lacks runs foehn post derive in the background (the window keeps
/// drawing) and reads the file it wrote in, saying which fields the case
/// gave none of; Cancel stops a run and leaves no file. Every control is
/// named. Breaks when the run blocks the window, or its file is not read
/// in as the next step of the result.
#[cfg(unix)]
#[test]
fn foehncraft_fields_from_the_window() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("murmel-window-foehn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let result = dir.join("fields.vtkhdf");
    std::fs::copy(&fixture, &result).unwrap();
    std::fs::write(dir.join("restart.h5"), b"").unwrap();
    std::fs::write(dir.join("case.resolved.toml"), b"").unwrap();
    // stand-ins for foehn: one that writes the result again, one that
    // takes its time. The slow one writes its file itself, as foehn does:
    // a `touch` is a process of its own, which outlives a stopped shell
    // and can make the file after Cancel removed it.
    let fake = |name: &str, body: String| {
        let p = dir.join(name);
        std::fs::write(
            &p,
            format!(
                "#!/bin/sh\nFILE=\"\"\nwhile [ $# -gt 0 ]; do if [ \"$1\" = --file ]; then FILE=\"$2\"; fi; shift; done\n{body}\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let quick = fake("foehn", format!("cp \"{}\" \"$FILE\"", fixture.display()));
    let slow = fake("slow-foehn", ": > \"$FILE\"; exec sleep 30".into());
    let ready = |h: &mut Harness<'_, MurmelApp>, program: &std::path::Path| {
        let s = &h.state().session;
        let mesh = s.mesh.as_ref().unwrap().path.clone();
        let plan = murmel_tools::foehn::plan_of(s).unwrap();
        h.state_mut().derived.foehn = Some(crate::foehn_rows::FoehnReady {
            mesh,
            ready: Ok((program.to_path_buf(), plan)),
        });
    };
    let mut h = harness();
    h.state_mut().open_path(result);
    h.run_steps(3);
    h.state_mut().open_derived();
    h.run_steps(2);
    h.get_by_label("Wall").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "FoehnCraft's rows");
    assert!(named(&h, "Show y⁺ on the walls"), "in the file");
    // Cancel: no file is left
    ready(&mut h, &slow);
    h.run_steps(2);
    h.get_by_label("Compute Wall treatment (u_τ, y*, blending) with FoehnCraft")
        .click();
    h.run_steps(3);
    assert!(h.state().foehn_job.is_some(), "running");
    assert!(named(&h, "Cancel foehn post derive"));
    let part = dir.join("derived.writing.vtkhdf");
    for _ in 0..500 {
        if part.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(part.exists(), "there is a file to remove");
    h.get_by_label("Cancel foehn post derive").click();
    h.run_steps(3);
    assert!(h.state().foehn_job.is_none(), "stopped");
    assert!(!part.exists());
    assert!(!dir.join("derived.vtkhdf").exists());
    // A run read in
    ready(&mut h, &quick);
    h.run_steps(2);
    h.get_by_label("Compute Wall treatment (u_τ, y*, blending) with FoehnCraft")
        .click();
    for _ in 0..100 {
        h.run_steps(1);
        if h.state().foehn_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    h.run_steps(2);
    assert!(h.state().foehn_job.is_none(), "done");
    assert_eq!(
        h.state().session.mesh.as_ref().unwrap().path,
        dir.join("derived.vtkhdf")
    );
    let note = h.state().derived.foehn_note.clone().unwrap_or_default();
    assert!(
        note.contains("FoehnCraft wrote no friction_velocity"),
        "{note}"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "after the run");
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: with a time series open the player bar shows below the
/// viewport with named controls, F6 reaches it between the viewport and
/// the properties, Next shows the next step, Play turns into Pause and
/// back, and full stop steps on. Breaks if the bar lost its names, its
/// buttons stopped calling the series tools, or Space and full stop no
/// longer reached the player.
#[test]
fn player_bar_steps_and_plays() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-player-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fields = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    for step in [10, 20, 30] {
        std::fs::copy(&fields, dir.join(format!("fields_{step:06}.vtkhdf"))).unwrap();
    }
    assert!(
        h.state_mut()
            .call("series.open", serde_json::json!({"path": dir}))
            .is_some()
    );
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "player bar");
    let step = |h: &Harness<'_, MurmelApp>| h.state().session.series.as_ref().unwrap().entry().step;
    assert_eq!(step(&h), 10);
    h.get_by_label("Next step").click();
    h.run_steps(2);
    assert_eq!(step(&h), 20);
    h.get_by_label("Play").click();
    h.run_steps(2);
    assert!(h.state().session.series.as_ref().unwrap().playback.playing);
    assert!(named(&h, "Pause"));
    h.get_by_label("Pause").click();
    h.run_steps(2);
    assert!(!h.state().session.series.as_ref().unwrap().playback.playing);
    // The keys: full stop steps on (wrapping round while looping).
    let before = step(&h);
    h.key_press(egui::Key::Period);
    h.run_steps(2);
    assert_ne!(step(&h), before);
    // F6 from the viewport reaches the player next, also on the first
    // step, where "First step" is disabled and cannot take the focus.
    assert!(
        h.state_mut()
            .call("series.go", serde_json::json!({"to": "first"}))
            .is_some()
    );
    h.run_steps(2);
    assert_eq!(step(&h), 10);
    let mut seen = Vec::new();
    for _ in 0..7 {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
        seen.push(focused_pane(&h).unwrap_or_default());
    }
    let at = seen.iter().position(|p| p == "Viewport").unwrap();
    assert_eq!(seen[at + 1], "Player", "{seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: *Object* in the ride's bar lists the five objects with
/// named controls, puts the one clicked in front and stays open to try
/// another, its colour has a window that works, Esc closes these and not
/// the ride, O hides the object, and a file of which nothing is known asks once which way it flies, showing
/// the direction chosen at once. Breaks when the menu lost the tool, a
/// picker goes back into the menu (it closes with it), or a file flies
/// sideways without a word.
#[test]
fn the_object_of_the_ride_is_chosen_in_its_bar() {
    let mut h = ride_window();
    h.state_mut().call("ride.set", serde_json::json!({}));
    h.state_mut()
        .call("ride.go", serde_json::json!({"share": 0.5}));
    h.run_steps(2);
    let object = |h: &Harness<'_, MurmelApp>| {
        let ride = h.state().session.display.ride.as_ref().unwrap();
        ride.object.clone()
    };
    h.get_by_label("Object").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the object's menu");
    h.get_by_label("Dart").click();
    h.run_steps(3);
    assert_eq!(object(&h).shape, murmel_engine::rider::Shape::Dart);
    h.get_by_label("Colour…").click();
    h.run_steps(3);
    assert!(named(&h, "Colour of the object in front"));
    h.get_by_label_contains("Palette colour 1 ").click();
    h.run_steps(3);
    assert!(object(&h).color.is_some(), "the colour window colours it");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().color_edit.is_none(), "Esc closes that window");
    h.get_by_label("Object").click();
    h.run_steps(3);
    h.get_by_label("Jet").click();
    h.run_steps(3);
    assert!(h.query_by_label("Dart").is_some(), "a click keeps it open");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label("Dart").is_none(), "Esc closes the menu");
    assert!(h.state().session.riding.is_some(), "and not the ride");
    h.key_press(egui::Key::O);
    h.run_steps(2);
    assert!(!object(&h).shown);
    let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/stl/cylinder.stl");
    h.state_mut().ride_file(serde_json::json!({ "path": stl }));
    h.run_steps(3);
    assert!(object(&h).shown, "a file just chosen shows");
    assert_eq!(problems(&h), Vec::<String>::new(), "the question");
    h.get_by_label("Its nose points along -Y").click();
    h.run_steps(3);
    assert_eq!(
        object(&h).own.unwrap().nose,
        murmel_engine::rider::Axis::NegY
    );
    h.get_by_label("Looks right").click();
    h.run_steps(3);
    assert!(h.query_by_label("Looks right").is_none());
    assert_eq!(object(&h).own.unwrap().nose.key(), "-y");
}

/// Invariant: on the ride the readout is in view and told by the
/// viewport's name, N hides it, the ride's settings choose its field and
/// open the movie window with the ride as its motion and its length told.
/// Breaks when the readout is only painted, or the movie window starts
/// with a turn around while you ride.
#[test]
fn the_ride_has_a_readout_and_a_movie() {
    let mut h = ride_window();
    h.state_mut().call("ride.set", serde_json::json!({}));
    h.state_mut()
        .call("ride.go", serde_json::json!({"share": 0.5}));
    h.run_steps(2);
    let told = |h: &Harness<'_, MurmelApp>| h.query_by_label_contains("Distance ").is_some();
    assert!(told(&h));
    h.key_press(egui::Key::N);
    h.run_steps(3);
    assert!(!told(&h), "N hides it");
    h.key_press(egui::Key::N);
    h.run_steps(3);
    h.get_by_label("Ride settings").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the ride's settings");
    assert!(named(&h, "Value shown: Automatic"));
    h.get_by_label("Movie of the ride…").click();
    h.run_steps(3);
    assert!(h.state().movie.open);
    assert_eq!(h.state().movie.motion, murmel_tools::movie::Motion::Ride);
    assert_eq!(problems(&h), Vec::<String>::new(), "the movie window");
    assert!(h.query_by_label_contains("s of flight, no stops").is_some());
}

/// Invariant: a circle chosen in the Flight path window's Shape menu goes
/// round the model with two handles; dragging its start changes its size
/// in one undo step, a click in the view leaves it alone, the values are
/// typed, every control has a name for each shape, and Shift + F flies it
/// with its centre in the middle of the view. Breaks if the handles are
/// taken for points or a click adds one to the shape.
#[test]
fn a_flight_path_takes_a_shape() {
    use murmel_engine::route::Shape;
    let mut h = ride_window();
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::F);
    h.run_steps(3);
    let shape = |h: &Harness<'_, MurmelApp>| {
        let r = h.state().session.display.routes.first();
        r.and_then(|r| r.shape)
    };
    for (entry, kind) in [
        ("Straight line from inlet to outlet", "line"),
        ("Spiral round the model", "spiral"),
        ("Circle round the model", "circle"),
    ] {
        h.get_by_label("Shape").click();
        h.run_steps(3);
        h.get_by_label(entry).click();
        h.run_steps(3);
        assert_eq!(shape(&h).unwrap().key(), kind);
        assert_eq!(problems(&h), Vec::<String>::new(), "{kind}");
    }
    assert_eq!(h.state().session.display.routes.len(), 1);
    assert!(named(&h, "Look at: The centre"));
    // It steps back until all of it is in view.
    h.state_mut()
        .call("view.standard", serde_json::json!({"view": "top"}));
    h.state_mut().route.step_back = true;
    h.run_steps(3);
    let view = h.state().viewport_rect;
    let inside = h.state().route.spots.iter().all(|s| view.contains(s.1));
    assert!(inside, "{:?}", h.state().route.spots);
    let was = shape(&h).unwrap();
    let radius = |s: Shape| match s {
        Shape::Circle { radius, .. } => radius,
        s => panic!("{s:?}"),
    };
    let spots = h.state().route.spots.clone();
    assert_eq!(spots.len(), 2);
    let out = (spots[1].1 - spots[0].1) * 0.5;
    drag(&mut h, spots[1].1, out, 5);
    h.run_steps(3);
    let now = shape(&h).unwrap();
    let grown = radius(now) / radius(was);
    assert!((1.4..1.6).contains(&grown), "{grown}");
    let at = h.state().viewport_rect.left_bottom() + egui::vec2(30.0, -60.0);
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    assert_eq!(shape(&h), Some(now), "a click changes nothing");
    h.state_mut().call("journal.undo", serde_json::json!({}));
    assert_eq!(shape(&h), Some(was), "the drag is one step");
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F);
    h.run_steps(3);
    let s = &h.state().session;
    assert!(s.riding.is_some());
    let to = glam::DVec3::from(was.center()) - s.camera.eye();
    let ahead = glam::DVec3::from(s.camera.target) - s.camera.eye();
    assert!(to.angle_between(ahead).to_degrees() < 1.0);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.get_by_label("Turn into points").click();
    h.run_steps(3);
    assert!(shape(&h).is_none());
    assert_eq!(h.state().route.spots.len(), 24);
    assert_eq!(problems(&h), Vec::<String>::new(), "points again");
}

/// Invariant: a path read from a file shows in the Flight path window with
/// its file; another unit or curve chosen there reads it again into the
/// same path; once its points are changed the row is gone, so a choice
/// cannot undo the change. Breaks when a reading again adds a path or the
/// row outlives a change.
#[test]
fn a_flight_path_comes_from_a_file() {
    let mut h = ride_window();
    let dir = std::env::temp_dir().join(format!("murmel-window-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = dir.join("tour.csv");
    std::fs::write(&list, "x;y;z\n0,5;0;0\n1,5;0,5;0\n2,5;0;0\n").unwrap();
    h.state_mut().load_route(&list);
    h.run_steps(4);
    assert!(h.state().route.open);
    assert!(h.query_by_label_contains("From tour.csv").is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "a list of points");
    let first = |h: &Harness<'_, MurmelApp>| h.state().session.display.routes[0].points[0];
    assert_eq!(first(&h), [0.5, 0.0, 0.0]);
    h.get_by_label("Numbers in: the model's unit").click();
    h.run_steps(3);
    h.get_by_label("cm").click();
    h.run_steps(4);
    assert_eq!(h.state().session.display.routes.len(), 1);
    assert!((first(&h)[0] - 0.005).abs() < 1e-15);

    let step = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/step/path_rings_inch.step");
    h.state_mut().load_route(&step);
    h.run_steps(4);
    assert_eq!(h.state().session.display.routes.len(), 2);
    assert_eq!(h.state().route.which, 1);
    assert_eq!(problems(&h), Vec::<String>::new(), "two curves");
    let l = h.get_by_label_contains("Curve: 1 of 2");
    l.click();
    h.run_steps(3);
    h.get_by_label_contains("2 of 2").click();
    h.run_steps(4);
    assert_eq!(h.state().session.display.routes.len(), 2);
    assert!(
        h.query_by_label_contains("Curve: 2 of 2, length 0.0628")
            .is_some()
    );
    let input = serde_json::json!({"route": 2, "remove": true});
    h.state_mut().call("route.point", input);
    h.run_steps(3);
    assert!(h.query_by_label_contains("From path_rings_inch").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Invariant: Shift + R records how the view is flown, clicks set no point
/// meanwhile, Esc ends it and one path that looks as it was flown is there
/// after one undo step; Smoothing changes that same path; a view that did
/// not move makes none. Breaks when a frame of the recording is a step of
/// its own, a pause is lost, or smoothing again adds a path.
#[test]
fn a_flight_is_recorded_and_smoothed() {
    let mut h = ride_window();
    let steps = |h: &Harness<'_, MurmelApp>| h.state().session.journal.undo.len();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
    h.run_steps(4);
    assert!(h.query_by_label_contains("Recording,").is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "while recording");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
    h.run_steps(3);
    assert!(h.state().session.display.routes.is_empty(), "nothing moved");

    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::F);
    h.run_steps(3);
    h.get_by_label("Record a flight").click();
    h.run_steps(3);
    assert!(h.state().route.recorder.is_some());
    assert!(!h.state().routing(), "clicks set no point");
    for i in 0..40 {
        // The view turns about the model, as a drag turns it.
        h.state_mut().session.camera.yaw_deg += 1.5 + f64::from(i % 3);
        h.run_steps(1);
    }
    let before = steps(&h);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.state().route.recorder.is_none() && h.state().route.open);
    assert_eq!(steps(&h), before + 1);
    let r = |h: &Harness<'_, MurmelApp>| h.state().session.display.routes[0].clone();
    let first = r(&h);
    assert_eq!(first.look, murmel_engine::route::Look::Flown);
    assert_eq!(first.aims.len(), first.points.len());
    assert_eq!(problems(&h), Vec::<String>::new(), "recorded");
    assert!(h.query_by_label_contains("Recorded,").is_some());
    h.state_mut().smooth_recorded(0.0);
    h.run_steps(3);
    assert_eq!(h.state().session.display.routes.len(), 1);
    assert_ne!(r(&h).points, first.points);
    assert!(h.query_by_label_contains("Recorded,").is_some());
    let input = serde_json::json!({"route": 1, "remove": true});
    h.state_mut().call("route.point", input);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Recorded,").is_none());

    // The ride takes over what is being recorded.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
    h.run_steps(2);
    h.state_mut().session.camera.yaw_deg += 40.0;
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F);
    h.run_steps(4);
    assert!(h.state().route.recorder.is_none());
    assert_eq!(h.state().session.display.routes.len(), 2);
    assert!(h.state().session.riding.is_some());
}

/// Invariant: Alt + F opens the Flight path window; clicks in the view
/// add points (over the model and over nothing), a click on the line adds
/// one between, a drag of a dot moves that point alone and is one undo
/// step, its menu removes it, A adds one at the eye, and Shift + F flies
/// along the path, which hides the points; every control has a name; Esc
/// closes the window, and then a click picks again. Breaks if the view's
/// click goes elsewhere, a dot's drag turns the view, or each frame of a
/// drag is a step of its own.
#[test]
fn a_flight_path_is_clicked_dragged_and_flown() {
    let mut h = ride_window();
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::F);
    h.run_steps(3);
    assert!(h.state().route.open);
    assert_eq!(problems(&h), Vec::<String>::new(), "without a path");
    let points = |h: &Harness<'_, MurmelApp>| {
        let r = h.state().session.display.routes.first();
        r.map(|r| r.points.clone()).unwrap_or_default()
    };
    let view = h.state().viewport_rect;
    let camera = h.state().session.camera.clone();
    let click = |h: &mut Harness<'_, MurmelApp>, at: egui::Pos2| {
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(1);
        }
        // Past the time of a double click.
        h.run_steps(4);
    };
    let at = |x: f32, y: f32| view.min + egui::vec2(x * view.width(), y * view.height());
    click(&mut h, at(0.5, 0.5));
    click(&mut h, at(0.3, 0.6));
    click(&mut h, at(0.05, 0.95));
    assert_eq!(points(&h).len(), 3, "two on the model, one over nothing");
    let spots = h.state().route.spots.clone();
    assert!(spots[2].1.distance(at(0.05, 0.95)) < 2.0, "{spots:?}");
    assert_eq!(problems(&h), Vec::<String>::new(), "with a path");

    // On the line between the first two: a point between them.
    let was = points(&h);
    let line = h.state().session.display.routes[0].curve().0;
    let (origin, radius) = h.state().session.frame();
    let aspect = f64::from(view.width() / view.height());
    let q = line[24];
    let [x, y] = camera.project(origin, radius, aspect, q).unwrap();
    let mid = at(0.5 * (x as f32 + 1.0), 0.5 * (1.0 - y as f32));
    click(&mut h, mid);
    let now = points(&h);
    assert_eq!((now.len(), now[0], now[2]), (4, was[0], was[1]));

    let dot = h.state().route.spots[1].1;
    drag(&mut h, dot, egui::vec2(40.0, 30.0), 5);
    h.run_steps(3);
    let moved = points(&h);
    assert_eq!((moved[0], moved[2], moved[3]), (now[0], now[2], now[3]));
    assert_ne!(moved[1], now[1]);
    let to = h.state().route.spots[1].1;
    assert!(to.distance(dot + egui::vec2(40.0, 30.0)) < 8.0, "{to:?}");
    assert_eq!(h.state().session.camera, camera, "the view stays");
    h.state_mut().call("journal.undo", serde_json::json!({}));
    assert_eq!(points(&h), now, "the drag is one step");
    h.state_mut().call("journal.redo", serde_json::json!({}));
    h.run_steps(2);

    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(to));
        h.event(egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.run_steps(2);
    // The window has a button of that name too: the menu's comes last.
    h.query_all_by_label("Remove point 2")
        .last()
        .unwrap()
        .click();
    h.run_steps(3);
    assert_eq!(points(&h).len(), 3);
    h.key_press(egui::Key::A);
    h.run_steps(2);
    let eye: [f64; 3] = camera.eye().into();
    assert_eq!(points(&h)[3], eye);

    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F);
    h.run_steps(3);
    let track = h.state().session.display.ride.clone().unwrap().track;
    assert!(
        matches!(track, murmel_engine::ride::Track::Route { route: 1, .. }),
        "{track:?}"
    );
    assert!(h.state().session.riding.is_some());
    assert!(h.state().route.spots.is_empty());
    assert!(h.query_by_label("New path").is_none(), "out of the way");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().session.riding.is_none() && h.state().route.open);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().route.open);
    click(&mut h, at(0.5, 0.5));
    assert_eq!(points(&h).len(), 4);
    assert!(!h.state().session.display.selection.is_empty());
}

/// The window with a flow result in a duct, for the ride.
fn ride_window() -> Harness<'static, MurmelApp> {
    let mut h = harness();
    let fields = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(fields);
    h.run_steps(3);
    h
}

/// Invariant: Shift + F gets on a ride without anything set up, its bar
/// shows with named controls below the viewport and F6 reaches it, the
/// ride moves by itself; Space stands still (and is the ride's, not the
/// series'), X makes a stop, a drag of the view turns the head and
/// leaves the place, K keeps that view, V changes the view, and Esc puts
/// the earlier view back. Breaks if the ride lost its keys, a drag of
/// the view ended it, or a control lost its name.
#[test]
fn the_ride_flies_stops_and_looks_around() {
    let mut h = ride_window();
    let before = h.state().session.camera.clone();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F);
    h.run_steps(8);
    let r = |h: &Harness<'_, MurmelApp>| h.state().session.riding.clone().unwrap();
    assert!(r(&h).playing);
    assert!(r(&h).time > 0.0, "the ride moves on by itself");
    assert_eq!(problems(&h), Vec::<String>::new(), "the ride's bar");
    let mut seen = Vec::new();
    for _ in 0..8 {
        h.key_press(egui::Key::F6);
        h.run_steps(1);
        seen.push(focused_pane(&h).unwrap_or_default());
    }
    let at = seen.iter().position(|p| p == "Viewport").unwrap();
    assert_eq!(seen[at + 1], "Ride", "{seen:?}");
    // Back to the view, whose keys are the ride's now.
    while focused_pane(&h).as_deref() != Some("Viewport") {
        h.key_press(egui::Key::F6);
        h.run_steps(1);
    }
    h.key_press(egui::Key::Space);
    h.run_steps(2);
    assert!(!r(&h).playing);
    h.state_mut()
        .call("ride.go", serde_json::json!({"share": 0.5}));
    h.key_press(egui::Key::X);
    h.run_steps(2);
    let stops = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .display
            .ride
            .as_ref()
            .unwrap()
            .stops
            .clone()
    };
    assert_eq!(stops(&h).len(), 1);
    let eye = h.state().session.camera.eye();
    let ahead = h.state().session.camera.to_eye();
    let middle = h.state().viewport_rect.center();
    drag(&mut h, middle, egui::vec2(160.0, 0.0), 4);
    h.run_steps(2);
    let cam = h.state().session.camera.clone();
    assert!(cam.eye().distance(eye) < 1e-9, "the place stays");
    let turned = cam.to_eye().dot(ahead).clamp(-1.0, 1.0).acos().to_degrees();
    assert!(turned > 5.0, "the head turned {turned} degrees");
    h.key_press(egui::Key::K);
    h.run_steps(2);
    assert_eq!(stops(&h)[0].looks.len(), 1);
    assert!(h.state().session.camera.looks_as(&cam), "the picture stays");
    assert_eq!(problems(&h), Vec::<String>::new(), "at a stop");
    h.key_press(egui::Key::V);
    h.run_steps(2);
    assert_eq!(
        h.state().session.display.ride.as_ref().unwrap().how.view,
        murmel_engine::ride::View::Nose
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().session.riding.is_none());
    assert_eq!(h.state().session.camera, before);
}

/// Invariant: the slider moves the ride, a stop's mark dragged past
/// another stop keeps its hold of the same stop, its menu changes the
/// seconds and removes it, the ride's settings are named and change the
/// ride; the wheel moves along and ends nothing. Breaks if a drag took
/// hold of the neighbour stop or a menu entry lost its call.
#[test]
fn stops_are_dragged_along_the_slider() {
    let mut h = ride_window();
    let call = |h: &mut Harness<'_, MurmelApp>, tool: &str, v: serde_json::Value| {
        assert!(h.state_mut().call(tool, v.clone()).is_some(), "{tool} {v}");
        h.run_steps(2);
    };
    call(&mut h, "ride.set", serde_json::json!({}));
    call(
        &mut h,
        "ride.stop",
        serde_json::json!({"at": 0.3, "hold": 1.0}),
    );
    call(
        &mut h,
        "ride.stop",
        serde_json::json!({"at": 0.5, "hold": 4.0}),
    );
    call(&mut h, "ride.go", serde_json::json!({"share": 0.7}));
    let holds = |h: &Harness<'_, MurmelApp>| {
        let r = h.state().session.display.ride.clone().unwrap();
        r.stops.iter().map(|s| (s.at, s.hold)).collect::<Vec<_>>()
    };
    let slider = h.get_by_label("Place along the way").rect();
    let mark = h.get_by_label("Stop 1 at 30 %").rect().center();
    // The slider starts where the view does, a little into the line.
    let first = h.state_mut().session.ride_way().unwrap().path.first();
    let by = (0.4 / (1.0 - first)) as f32 * slider.width();
    drag(&mut h, mark, egui::vec2(by, 0.0), 8);
    h.run_steps(2);
    let now = holds(&h);
    assert_eq!(now[0], (0.5, 4.0), "{now:?}");
    assert_eq!(now[1].1, 1.0);
    assert!((now[1].0 - 0.7).abs() < 0.03, "{now:?}");
    // Away from the mark, so its tip does not say its name twice.
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(700.0, 300.0)));
    h.run_steps(3);
    let n = h.state().session.display.ride.as_ref().unwrap().stops[1].at;
    let mark = h
        .get_by_label(&format!("Stop 2 at {:.0} %", 100.0 * n))
        .rect()
        .center();
    right_click(&mut h, mark);
    assert!(named(&h, "Circle the place"));
    assert_eq!(problems(&h), Vec::<String>::new(), "a stop's menu");
    h.get_by_label("Remove this stop").click();
    h.run_steps(3);
    assert_eq!(holds(&h), [(0.5, 4.0)]);
    h.get_by_label("Ride settings").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the ride's settings");
    h.get_by_label("Leaning").click();
    h.run_steps(3);
    let how = h.state().session.display.ride.as_ref().unwrap().how;
    assert_eq!(how.horizon, murmel_engine::ride::Horizon::Bank);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    if h.state().session.riding.is_none() {
        call(&mut h, "ride.go", serde_json::json!({"share": 0.7}));
    }
    let time = h.state().session.riding.as_ref().unwrap().time;
    let at = h.state().viewport_rect.center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 50.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(6);
    let after = h
        .state()
        .session
        .riding
        .as_ref()
        .expect("still riding")
        .time;
    assert!(after > time, "{time} to {after}");
}

/// Invariant: a right-click on a streamline offers to fly along it and on
/// a face of the mesh to fly through that point; choosing it flies along
/// that very line. Breaks if the line under the pointer is taken from
/// the wrong set, or a point on an opening is refused.
#[test]
fn a_right_click_starts_the_ride() {
    let mut h = ride_window();
    h.state_mut().call(
        "stream.set",
        serde_json::json!({"seed": "line", "count": 5, "from": [0.5, 0.2, 0.5], "to": [0.5, 0.8, 0.5]}),
    );
    h.run_steps(3);
    let r = h.state().viewport_rect;
    let place = |h: &Harness<'_, MurmelApp>, p: [f64; 3]| {
        let s = &h.state().session;
        let m = &s.mesh.as_ref().unwrap().surface;
        let aspect = (r.width() / r.height()) as f64;
        let [x, y] = s.camera.projector(m.origin, m.radius, aspect)(p).unwrap();
        r.center() + egui::vec2(0.5 * x as f32 * r.width(), -0.5 * y as f32 * r.height())
    };
    let p = {
        let d = &h.state().session.display;
        let t = d.stream_traces.as_ref().unwrap().0[0].clone().unwrap();
        let l = &t.lines[2].points;
        l[l.len() / 2]
    };
    let at = place(&h, p);
    right_click(&mut h, at);
    assert!(named(&h, "Fly through this point"));
    h.get_by_label("Fly along this line").click();
    h.run_steps(4);
    use murmel_engine::ride::Track;
    let track = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .display
            .ride
            .as_ref()
            .unwrap()
            .track
            .clone()
    };
    assert_eq!(track(&h), Track::Line { stream: 1, line: 3 });
    assert!(h.state().session.riding.as_ref().unwrap().playing);
    h.state_mut().call("ride.end", serde_json::json!({}));
    h.state_mut().call("stream.clear", serde_json::json!({}));
    h.run_steps(3);
    right_click(&mut h, r.center());
    assert!(!named(&h, "Fly along this line"));
    h.get_by_label("Fly through this point").click();
    h.run_steps(4);
    assert!(
        matches!(track(&h), Track::Through { .. }),
        "{:?}",
        h.state().error
    );
    assert!(h.state().session.riding.is_some());
}

/// Invariant: a playing series reads its next step ahead on a thread of
/// its own and shows every step in turn. Breaks if the player waited
/// for a reading that never came, or skipped steps.
#[test]
fn playing_reads_ahead() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-ahead-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fields = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    for step in [10, 20, 30] {
        std::fs::copy(&fields, dir.join(format!("fields_{step:06}.vtkhdf"))).unwrap();
    }
    let app = h.state_mut();
    assert!(
        app.call("series.open", serde_json::json!({"path": dir}))
            .is_some()
    );
    assert!(
        app.call(
            "series.play",
            serde_json::json!({"playing": true, "rate": 60.0, "loop": false})
        )
        .is_some()
    );
    let mut seen = Vec::new();
    for _ in 0..400 {
        h.run_steps(1);
        let r = h.state().session.series.as_ref().unwrap();
        if seen.last() != Some(&r.entry().step) {
            seen.push(r.entry().step);
        }
        if !r.playback.playing {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(seen, vec![10, 20, 30]);
    assert!(h.state().ahead.is_none(), "nothing left reading");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's card of 2026-11-24, "Range over all
/// steps"): with a series open, a field shown is coloured over every
/// step, read by the window on a thread of its own; the range then
/// spans the steps and stays while the player steps on. Breaks if the
/// window never started the reading, or the colours rescaled per step.
#[test]
fn range_over_the_steps_reads_in_the_background() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-steps-range-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let vtu = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/box/foehncraft.vtu"),
    )
    .unwrap();
    for (step, factor) in [(10, 1.0f64), (20, 3.0)] {
        let values: Vec<String> = (0..20)
            .map(|k| {
                if k < 4 {
                    (factor * (k + 1) as f64).to_string()
                } else {
                    "nan".into()
                }
            })
            .collect();
        let array = format!(
            "<DataArray type=\"Float64\" Name=\"t\" format=\"ascii\">\n{}\n</DataArray>\n</CellData>",
            values.join("\n")
        );
        std::fs::write(
            dir.join(format!("s_{step}.vtu")),
            vtu.replacen("      </CellData>", &array, 1),
        )
        .unwrap();
    }
    let m = serde_json::json!({"format": "foehncraft.series", "format_version": 1, "entries": [
        {"step": 10, "files": {"fields": "s_10.vtu"}},
        {"step": 20, "files": {"fields": "s_20.vtu"}}]});
    std::fs::write(dir.join("series.json"), m.to_string()).unwrap();
    let app = h.state_mut();
    assert!(
        app.call(
            "series.open",
            serde_json::json!({"path": dir.join("series.json")})
        )
        .is_some()
    );
    assert!(
        app.call(
            "display.color_by",
            serde_json::json!({"by": "field", "field": "t"})
        )
        .is_some()
    );
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().session.field_range() == Some((1.0, 12.0)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(h.state().session.field_range(), Some((1.0, 12.0)));
    h.get_by_label("Next step").click();
    h.run_steps(2);
    assert_eq!(h.state().session.field_range(), Some((1.0, 12.0)));
    assert_eq!(problems(&h), Vec::<String>::new(), "player bar");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's cards of 2026-11-24, "Shown field on
/// label and tree" and "Follow steps, plus history plot"): with a field
/// colouring the mesh, a probe's tree row gives that field's value at
/// the probe, and the Probe history window reads the history on a
/// thread of its own, then shows a named plot, the field picker and
/// Export CSV, every control named. Breaks if the row went back to the
/// cell alone, or the window never took the reading.
#[test]
fn probe_values_and_history_window() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut()
        .call("probe.add", serde_json::json!({"at": {"cell": 3}}));
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    h.run_steps(3);
    let row = h.root().children_recursive().find_map(|n| {
        n.accesskit_node()
            .label()
            .filter(|l| l.starts_with("Probe 1: pressure "))
    });
    assert!(row.is_some(), "the probe's row gives the pressure there");
    h.state_mut().open_probe_history();
    for _ in 0..300 {
        h.run_steps(1);
        if h.state().history.job.is_none()
            && murmel_tools::probe::kept(&h.state().session).is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(3);
    assert!(
        murmel_tools::probe::kept(&h.state().session).is_some(),
        "the history was read"
    );
    let plot = h.root().children_recursive().find_map(|n| {
        n.accesskit_node()
            .label()
            .filter(|l| l.ends_with("at each probe over the run"))
    });
    assert_eq!(plot.as_deref(), Some("pressure at each probe over the run"));
    assert!(h.query_by_label("Export CSV…").is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "probe history window");
}

/// Invariant: the Run monitor opens without a mesh, lists the runs with
/// named controls, draws the plots as a named image, and its controls
/// call the runs tools (hiding a run, the x axis over time). Breaks if
/// the window lost its names or a control stopped calling its tool; the
/// tools' tests do not open the window.
#[test]
fn run_monitor_window_compares_runs() {
    let mut h = harness();
    let runs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/runs");
    for r in ["cavity-32", "cavity-48"] {
        let e = h
            .state_mut()
            .call("runs.open", serde_json::json!({"path": runs.join(r)}));
        assert!(e.is_some(), "{r}");
    }
    h.state_mut().call(
        "runs.set",
        serde_json::json!({"run": "r2", "label": "fine"}),
    );
    h.state_mut().toggle_run_monitor();
    h.run_steps(3);
    assert!(
        h.query_by_label("Run monitor plots").is_some(),
        "the plots are named"
    );
    assert!(h.query_by_label("Show fine").is_some(), "a run's check box");
    assert!(h.query_by_label("Close fine").is_some());
    h.get_by_label("Show fine").click();
    h.run_steps(2);
    assert!(h.state().session.runs.runs[1].hidden, "unticked: hidden");
    h.get_by_label("Time").click();
    h.run_steps(2);
    // These steady runs have no time column: the x axis is time, and a
    // note says why their lines are left out.
    let view = h.state().session.runs.view(&h.state().i18n, None);
    assert!(
        view.notes.iter().any(|n| n.contains("has no time column")),
        "a note says why the lines are left out"
    );
    assert_eq!(
        h.state().session.runs.spec.x,
        murmel_engine::monitor::XKind::Time
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "run monitor window");
}

/// Invariant: with a run's tables open the chart panel shows above the
/// viewport's bottom with named controls and the statistics, F6 reaches
/// it, choosing another chart in its combo box calls charts.show, and
/// the palette's command hides it. Breaks if the panel lost its names,
/// its controls stopped calling the chart tools, or the region left F6.
#[test]
fn chart_panel_shows_and_switches() {
    let mut h = harness();
    let run =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/spray-run");
    assert!(
        h.state_mut()
            .call("charts.open", serde_json::json!({"path": run}))
            .is_some()
    );
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "chart panel");
    assert!(named(&h, "Liquid mass flow through the datums"));
    assert!(shows(&h, "Spray"), "the statistics show");
    assert!(shows(&h, "8.28 g"), "8.28 g left through the outlet");
    assert!(
        h.state_mut()
            .call(
                "charts.show",
                serde_json::json!({"chart": "histogram", "datums": ["floor"]})
            )
            .is_some()
    );
    h.run_steps(3);
    assert!(named(&h, "Datum"));
    assert!(named(&h, "Droplet sizes through floor up to step 300"));
    assert_eq!(problems(&h), Vec::<String>::new(), "histogram");
    let mut seen = Vec::new();
    for _ in 0..8 {
        h.key_press(egui::Key::F6);
        h.run_steps(2);
        seen.push(focused_pane(&h).unwrap_or_default());
    }
    assert!(seen.iter().any(|p| p == "Charts"), "{seen:?}");
    let hide = murmel_tools::commands::commands()
        .into_iter()
        .find(|c| c.id == "charts.show:toggle")
        .unwrap();
    let (tool, input) = hide.input(&h.state().session).unwrap();
    h.state_mut().call(tool, input);
    h.run_steps(3);
    assert!(!h.state().session.charts.as_ref().unwrap().visible);
    assert!(!named(&h, "Datum"));
}

/// The README picture of the chart panel (not a check): the window with
/// a FoehnCraft spray run, its parcels, the player and the charts, drawn
/// with wgpu. `MURMEL_README_RUN` names the run folder (FoehnCraft's
/// `spray_datums` gallery case, tools/readme-spray/README.md) and
/// `MURMEL_README_OUT` the PNG to write.
#[test]
#[ignore = "README picture: needs MURMEL_README_RUN and MURMEL_README_OUT and a GPU or lavapipe"]
fn readme_chart_panel() {
    let run = std::path::PathBuf::from(std::env::var("MURMEL_README_RUN").unwrap());
    let out = std::path::PathBuf::from(std::env::var("MURMEL_README_OUT").unwrap());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1040.0))
        .wgpu()
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(2);
    let calls = [
        (
            "mesh.open",
            serde_json::json!({"path": run.join("fields.vtkhdf")}),
        ),
        ("series.open", serde_json::json!({"path": run, "step": 150})),
        ("slice.set", serde_json::json!({"axis": "z"})),
        (
            "display.color_by",
            serde_json::json!({"by": "field", "field": "velocity"}),
        ),
        (
            "parcels.set",
            serde_json::json!({"color": "diameter", "map": "inferno", "scale": 2}),
        ),
        ("view.standard", serde_json::json!({"view": "top"})),
        ("select.clear", serde_json::json!({})),
        ("charts.show", serde_json::json!({"chart": "mass_flow"})),
    ];
    for (id, input) in calls {
        let r = h.state_mut().call_envelope(id, input.clone());
        assert!(r.ok(), "{id} {input}: {:?}", r.diagnostics);
    }
    h.state_mut().show_tree = false;
    h.state_mut().show_props = false;
    h.run_steps(6);
    let img = h.render().unwrap();
    img.save(&out).unwrap();
}

/// Whether a node's name starts with `text`.
fn named_from(h: &Harness<'_, MurmelApp>, text: &str) -> bool {
    h.root().children_recursive().any(|n| {
        let a = n.accesskit_node();
        [a.label(), a.value()]
            .into_iter()
            .flatten()
            .any(|t| t.starts_with(text))
    })
}

/// Invariant (the maintainer's card 1 of 2026-11-24, overview plus
/// regions): in the window a box drawn on an overview reads its blocks on
/// a thread of its own; the status bar says how many and of how many
/// cells, with Cancel, the tree's note tells the blocks shown once they
/// are in, and Esc stops a read, which leaves the blocks shown as they
/// were. Every control keeps a clean name. Breaks when the read holds the
/// window, the status or the note is lost, or Esc does not reach the
/// read; the engine tests do not draw the window.
#[test]
fn regions_on_an_overview_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-regions-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_some());
    assert!(named_from(&h, "Overview: the 776 cells"));
    assert!(named_from(&h, "A box, sphere or slab region reads"));
    h.state_mut().session.memory_budget = None;

    // A box near a corner: blocks 0 and 3, 200 cells.
    let corner =
        serde_json::json!({"shape": "box", "center": [0.4, 0.175, 0.1], "size": [0.4, 0.25, 0.1]});
    assert!(h.state_mut().call("region.set", corner).is_some());
    assert!(
        h.state().session.block_job.is_some(),
        "read in the background"
    );
    h.run_steps(1);
    assert!(
        named_from(&h, "Reading 2 blocks (200 cells) for the regions"),
        "the status bar"
    );
    assert!(named(
        &h,
        "Cancel. Stop reading these blocks; the overview stays (Esc)"
    ));
    let start = std::time::Instant::now();
    while h.state().session.block_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert_eq!(m.blocks.as_ref().unwrap().subset.blocks, vec![0, 3]);
    // In the overview's note, whose lines wrap with the tree's width.
    assert!(h.root().children_recursive().any(|n| {
        n.accesskit_node()
            .value()
            .is_some_and(|v| v.contains("The regions show the cells of 2 of the 8 blocks"))
    }));
    assert_eq!(problems(&h), Vec::<String>::new(), "blocks shown");

    // The box to the other end: another read, which Esc stops.
    let far = serde_json::json!({"center": [3.6, 1.825, 0.9]});
    assert!(h.state_mut().call("region.set", far).is_some());
    assert!(h.state().session.block_job.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    let s = &h.state().session;
    assert!(s.block_job.is_none());
    assert!(
        matches!(&s.blocks_problem, Some((_, None))),
        "{:?}",
        s.blocks_problem
    );
    let m = s.mesh.as_ref().unwrap();
    assert_eq!(m.blocks.as_ref().unwrap().subset.blocks, vec![0, 3]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's card 7 of 2026-11-24: the overview is the
/// surface, the block ranges and a preview grid): in the window a slice
/// on an overview reads the preview grid on a thread of its own; the
/// status bar says so with Cancel, the slice draws once the grid is in,
/// and the tree's note tells the grid. Esc stops a read. Every control
/// keeps a clean name. Breaks when the read holds the window, the status
/// or the note is lost, or Esc does not reach the read; the engine tests
/// do not draw the window.
#[test]
fn slices_on_an_overview_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-preview-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    // held, a read surely still runs when the test looks at it
    let hold = std::sync::Arc::new(std::sync::Mutex::new(()));
    let held = hold.lock().unwrap();
    let preview_hold = Some(hold.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.session.preview_cells = 16;
            app.session.preview_hold = preview_hold;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_some());

    assert!(
        h.state_mut()
            .call("slice.set", serde_json::json!({"axis": "x"}))
            .is_some()
    );
    assert!(
        h.state().session.preview_job.is_some(),
        "read in the background"
    );
    h.run_steps(1);
    assert!(
        named_from(&h, "Sampling the volume on a preview grid"),
        "the status bar"
    );
    assert!(named(
        &h,
        "Cancel. Stop sampling; the slices show again when you add one (Esc)"
    ));
    drop(held);
    let start = std::time::Instant::now();
    while h.state().session.preview_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert!(m.fields.preview().is_some());
    assert!(m.surface.triangles() > 0, "the slice draws");
    // the tree's note, after what it says of the overview and the regions
    let note = "Slices, iso-surfaces and arrows show on a preview grid of 16 × 8 × 4 cells";
    assert!(h.root().children_recursive().any(|n| {
        let a = n.accesskit_node();
        [a.label(), a.value()]
            .into_iter()
            .flatten()
            .any(|t| t.starts_with("Overview:") && t.contains(note))
    }));
    assert_eq!(problems(&h), Vec::<String>::new(), "preview shown");

    // Opened again and sliced: Esc stops the read.
    let _held = hold.lock().unwrap();
    let again = path.clone();
    h.state_mut().open_path(again);
    h.run_steps(3);
    opened(&mut h);
    assert!(
        h.state_mut()
            .call("slice.set", serde_json::json!({"axis": "y"}))
            .is_some()
    );
    assert!(h.state().session.preview_job.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    let s = &h.state().session;
    assert!(s.preview_job.is_none());
    assert!(
        matches!(&s.preview_problem, Some((1, None))),
        "{:?}",
        s.preview_problem
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's card 8 of 2026-11-24, a block cache for
/// probes): on an overview a probe reads the block of the file holding
/// it on a thread of its own, the window polling it, and its tree row
/// then gives the field colouring the mesh at the probe. Breaks when the
/// window never polls the read (the row stays "…" or "–"), or when the
/// call waits for it. The engine and tool tests read at once.
#[test]
fn probes_on_an_overview_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-probe-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_some());
    // (opened as an overview; the probe's block fits the budget)
    h.state_mut().session.memory_budget = None;
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    let b = mesh.bounds();
    let at: [f64; 3] = std::array::from_fn(|k| b.min[k] + 0.4 * (b.max[k] - b.min[k]));
    assert!(
        h.state_mut()
            .call("probe.add", serde_json::json!({"at": {"point": at}}))
            .is_some()
    );
    assert!(
        h.state().session.probe_blocks.job.is_some(),
        "read on a thread of its own"
    );
    let start = std::time::Instant::now();
    while h.state().session.probe_blocks.job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    let row = h.root().children_recursive().find_map(|n| {
        n.accesskit_node()
            .label()
            .filter(|l| l.starts_with("Probe 1: "))
    });
    let row = row.expect("the probe's row");
    assert!(row.starts_with("Probe 1: pressure "), "{row}");
    assert_eq!(problems(&h), Vec::<String>::new(), "probe on an overview");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's card 8 of 2026-11-24, a block cache for
/// streamlines): on an overview a streamline set is traced through the
/// blocks of the file on a thread of its own, the window polling it, and
/// its lines then draw; the controls keep clean names meanwhile and
/// after. Breaks when the window never polls the trace (no lines draw),
/// or when the call waits for it. The engine and tool tests trace at
/// once.
#[test]
fn streamlines_on_an_overview_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-stream-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_some());
    // (opened as an overview; the blocks the lines reach fit the budget)
    h.state_mut().session.memory_budget = None;
    let set = serde_json::json!({"new": true, "field": "velocity", "seed": "line", "count": 8});
    assert!(h.state_mut().call("stream.set", set).is_some());
    assert!(
        h.state().session.probe_blocks.stream_job.is_some(),
        "traced on a thread of its own"
    );
    let start = std::time::Instant::now();
    while h.state().session.probe_blocks.stream_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the trace never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    let s = &h.state().session;
    let t = s.display.stream_traces.as_ref().unwrap().0[0]
        .clone()
        .unwrap();
    assert!(
        t.fits(&s.display.streams[0]) && !t.lines.is_empty(),
        "{t:?}"
    );
    let m = s.mesh.as_ref().unwrap();
    assert!(!m.surface.stream_positions.is_empty(), "the lines draw");
    assert_eq!(
        problems(&h),
        Vec::<String>::new(),
        "streamlines on an overview"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's card 8 of 2026-11-24, stream slices and
/// iso-surfaces): on an overview a slice shows on the preview grid at
/// once, its Properties saying it is being cut, and once it has rested
/// the window cuts it through the blocks on a thread of its own and
/// draws its exact faces, Properties then telling the blocks; the
/// controls keep clean names meanwhile and after. Breaks when the window
/// never polls the cut (the grid's faces stay), or when the call waits
/// for it. The engine and tool tests cut at once or poll by hand.
#[test]
fn slices_on_an_overview_are_cut_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-cut-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_some());
    // (opened as an overview; the blocks the slice cuts fit the budget)
    h.state_mut().session.memory_budget = None;
    assert!(
        h.state_mut()
            .call("slice.set", serde_json::json!({"axis": "x"}))
            .is_some()
    );
    let rows = |h: &Harness<'_, MurmelApp>| -> Vec<String> {
        let s = &h.state().session;
        let m = s.mesh.as_ref().unwrap();
        murmel_engine::inspect::rows(m, &s.display, murmel_engine::display::Item::Slice(0))
            .into_iter()
            .map(|r| r.key.to_string())
            .collect()
    };
    assert!(
        h.state().session.display.block_cuts.is_none(),
        "not cut yet"
    );
    assert!(rows(&h).contains(&"cutting".to_string()), "{:?}", rows(&h));
    let start = std::time::Instant::now();
    let cut = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .display
            .block_cuts
            .as_ref()
            .is_some_and(|c| c.0.iter().any(|c| c.faces.is_some()))
    };
    while !cut(&h) {
        assert!(start.elapsed().as_secs() < 60, "the cut never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(
        rows(&h).contains(&"cut_blocks".to_string()),
        "{:?}",
        rows(&h)
    );
    assert!(h.state().session.probe_blocks.cut_job.is_none());
    let m = h.state().session.mesh.as_ref().unwrap();
    assert!(m.surface.triangles() > 0, "the slice draws");
    assert_eq!(problems(&h), Vec::<String>::new(), "slices on an overview");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's card 4 of 2026-11-24, a large legacy
/// file): opening a mesh that is not blocked and needs more than the
/// memory budget asks first: "Convert and open" converts it on a thread
/// of its own (the status bar following it) to a blocked copy beside it,
/// which opens as an overview; opening it again opens that copy at once;
/// "Open whole" opens the file itself whole; ticking "Convert large
/// meshes without asking" keeps that setting. Every control of the
/// question keeps a clean name. Breaks when the question is skipped
/// (the mesh opens whole beyond the budget), when a button does not do
/// what it says, when the window never polls the conversion, or when an
/// up-to-date copy is converted again. The engine test converts without
/// the window.
#[test]
fn a_large_mesh_that_is_not_blocked_is_offered_for_conversion() {
    let dir = std::env::temp_dir().join(format!("murmel-convert-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let vtu = dir.join("channel.vtu");
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/channel/foehncraft.vtu");
    std::fs::copy(&fixture, &vtu).unwrap();
    let copy = dir.join("channel.blocked.vtkhdf");
    let (open, config) = (vtu.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    assert!(h.state().session.mesh.is_none(), "asked before it opens");
    assert!(h.state().convert_offer.is_some());
    h.get_by_label("Open a large mesh");
    assert_eq!(problems(&h), Vec::<String>::new(), "the question");
    h.get_by_label("Convert large meshes without asking")
        .click();
    h.run_steps(1);
    h.get_by_label("Convert and open").click();
    h.run_steps(1);
    assert!(h.state().convert_offer.is_none());
    assert!(h.state().session.convert_large, "the setting kept");
    let start = std::time::Instant::now();
    while h.state().session.convert_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the conversion never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    opened(&mut h);
    let m = h.state().session.mesh.as_ref().expect("the copy opens");
    assert_eq!(m.path, copy);
    assert!(m.overview.is_some(), "as an overview");

    // Again: the up-to-date copy opens at once.
    h.state_mut().open_path(vtu.clone());
    h.run_steps(2);
    opened(&mut h);
    assert!(h.state().session.convert_job.is_none() && h.state().convert_offer.is_none());
    assert_eq!(h.state().session.mesh.as_ref().unwrap().path, copy);

    // Without the copy and the setting, "Open whole" opens the file.
    std::fs::remove_file(&copy).unwrap();
    h.state_mut().session.convert_large = false;
    h.state_mut().open_path(vtu.clone());
    h.run_steps(2);
    assert!(h.state().convert_offer.is_some());
    h.get_by_label("Open whole").click();
    h.run_steps(2);
    opened(&mut h);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert_eq!(m.path, vtu);
    assert_eq!(m.mesh.cell_count(), 776);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: on an overview the model tree has a "Block boxes" row
/// whose eye shows and hides the boxes of its blocks, named with how
/// many blocks there are and, once a region is drawn, how many it reads;
/// selecting it fills the Properties panel. Every control keeps a clean
/// name. Breaks when the row is missing on an overview or shown on a
/// mesh read whole, when its eye does not reach the boxes, or when its
/// name loses the counts; the engine and tool tests do not draw the
/// window.
#[test]
fn block_boxes_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-boxes-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    let n = {
        let s = &h.state().session;
        assert!(s.mesh.as_ref().unwrap().overview.is_some());
        s.display.block_boxes.as_ref().unwrap().count()
    };
    assert!(named(&h, &format!("Block boxes, {n}")));
    h.get_by_label("Show Block boxes").click();
    h.run_steps(2);
    {
        let s = &h.state().session;
        assert!(s.display.show_blocks);
        assert_eq!(s.mesh.as_ref().unwrap().surface.block_boxes, n);
    }
    assert!(named(&h, "Hide Block boxes"));
    // a region (within a budget its blocks fit): the row tells how many
    // blocks it reads
    h.state_mut().session.memory_budget = None;
    let b = mesh.bounds();
    let at: [f64; 3] = std::array::from_fn(|k| b.min[k] + 0.1 * (b.max[k] - b.min[k]));
    let size: [f64; 3] = std::array::from_fn(|k| 0.1 * (b.max[k] - b.min[k]));
    let region = serde_json::json!({"new": true, "shape": "box", "center": at, "size": size});
    assert!(h.state_mut().call("region.set", region).is_some());
    let start = std::time::Instant::now();
    while h.state().session.block_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "the read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    let read = h
        .state()
        .session
        .display
        .block_boxes
        .as_ref()
        .unwrap()
        .read
        .len();
    assert!(read > 0 && read < n);
    assert!(named(&h, &format!("Block boxes, {read} of {n} read")));
    h.get_by_label(&format!("Block boxes, {read} of {n} read"))
        .click();
    h.run_steps(2);
    assert!(named_from(&h, "Block boxes"), "the Properties heading");
    assert_eq!(problems(&h), Vec::<String>::new(), "block boxes shown");
    // read whole: no row
    h.state_mut()
        .open_path_as(path.clone(), murmel_engine::OpenMode::Whole);
    h.run_steps(3);
    opened(&mut h);
    assert!(h.state().session.mesh.as_ref().unwrap().overview.is_none());
    assert!(!named_from(&h, "Block boxes"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's card of 2026-11-24: beyond the memory
/// budget a blocked VTKHDF file opens as an overview): the model tree
/// says so, with the file's cells and blocks, and "Read the cells
/// anyway" opens the whole mesh; Settings shows the budget, as a named
/// box once one is set, and its checkbox gives it back to half the
/// memory; every control keeps a clean name. Breaks when the note or the
/// button is lost, the button opens the overview again, or the budget
/// box has no name; the engine and tool tests do not click.
#[test]
fn overview_in_the_window() {
    let dir = std::env::temp_dir().join(format!("murmel-overview-win-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, results) = murmel_mesh::read_results(&plain).unwrap();
    let path = dir.join("blocked.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
    let (open, config) = (path.clone(), dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = Some(config);
            app.bridge_path = None;
            // A budget of a byte: the file needs more.
            app.session.memory_budget = Some(1e-9);
            app.session.cache_dir = None;
            app.open_path(open);
            app
        });
    h.run_steps(3);
    opened(&mut h);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert!(m.overview.is_some(), "{:?}", h.state().error);
    assert_eq!(m.cells(), mesh.cell_count());
    let note = "Overview: the 776 cells in 8 blocks are not read.";
    assert!(
        h.root().children_recursive().any(|n| n
            .accesskit_node()
            .value()
            .is_some_and(|v| v.starts_with(note))),
        "the tree's note"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "an overview");

    h.get_by_label("Read the cells anyway").click();
    h.run_steps(3);
    opened(&mut h);
    let m = h.state().session.mesh.as_ref().unwrap();
    assert!(m.overview.is_none());
    assert_eq!(m.mesh.cell_count(), mesh.cell_count());
    assert!(!named(&h, "Read the cells anyway"));

    h.state_mut().settings_open = true;
    h.run_steps(2);
    assert!(named(&h, "Budget"), "the budget box");
    assert_eq!(problems(&h), Vec::<String>::new(), "settings with a budget");
    // The Settings window scrolls on a small screen: a click by AccessKit
    // reaches the box wherever it is.
    let half = |n: &AccessKitNode<'_>| {
        n.label()
            .is_some_and(|l| l.starts_with("Half of this computer's memory"))
    };
    h.get_by(half).click_accesskit();
    h.run_steps(3);
    assert_eq!(h.state().session.memory_budget, None);
    assert!(!named(&h, "Budget"));
    let _ = std::fs::remove_dir_all(dir);
}

/// The channel's result with nine spray parcels spread through its box,
/// in FoehnCraft's layout (`murmel_mesh::parcels::write_parcels`), in a
/// fresh folder of its own.
fn parcels_beside_the_channel(h: &mut Harness<'_, MurmelApp>) -> std::path::PathBuf {
    use murmel_mesh::{Field, Location};
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.run_steps(3);
    let b = h.state().session.mesh.as_ref().unwrap().mesh.bounds();
    let at = |t: f64| [0, 1, 2].map(|k| b.min[k] + t * (b.max[k] - b.min[k]));
    let points: Vec<[f64; 3]> = (1..=9).map(|i| at(f64::from(i) / 10.0)).collect();
    let n = points.len();
    let fields = vec![
        Field {
            name: "velocity".into(),
            unit: None,
            location: Location::Point,
            components: 3,
            values: (0..3 * n).map(|i| (i % 3) as f64).collect(),
        },
        Field {
            name: "diameter".into(),
            unit: None,
            location: Location::Point,
            components: 1,
            values: (1..=n).map(|i| i as f64 * 1e-5).collect(),
        },
    ];
    let dir = std::env::temp_dir().join(format!("murmel-parcel-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("parcels_000100.vtkhdf");
    murmel_mesh::parcels::write_parcels(&path, &points, &fields, 0.5, 100, "channel").unwrap();
    path
}

/// Invariant (D268, first milestone: spray parcels in the window): with
/// no parcels the tree offers a named "Open spray parcels…" button; with
/// a parcel file open the tree has a named row with an eye, a named
/// size box and a context menu, and the parcels a named colour bar of
/// their own whose title opens their settings; the bar's filter box,
/// the menu's size choice, the size box and the eye each change the
/// parcels through `parcels.set` (one undo step each), and choosing a
/// solid colour drops their bar. Breaks if a control calls nothing,
/// changes the display behind the tools' back or loses its name; the
/// tool tests (`parcel_tools`) do not click, and the README chart
/// picture only draws the parcels.
#[test]
fn spray_parcels_in_the_window() {
    use murmel_engine::parcel::Size;
    let mut h = harness();
    let path = parcels_beside_the_channel(&mut h);
    assert!(
        offers(&mut h, "Slices and surfaces", "Open spray parcels…"),
        "the open entry"
    );
    h.state_mut()
        .call("parcels.open", serde_json::json!({ "path": path }));
    h.run_steps(3);
    assert!(
        !offers(&mut h, "Slices and surfaces", "Open spray parcels…"),
        "no open entry now"
    );
    let label = h.state().parcels_label();
    assert!(
        label.starts_with("Parcels · parcels_000100.vtkhdf"),
        "{label}"
    );
    assert!(named(&h, &label), "the tree row");
    assert!(
        named(&h, "Colours of the spray parcels: diameter"),
        "the parcels' colour bar"
    );
    assert!(
        named_from(&h, "Colour bar of the spray parcels: diameter from "),
        "the bar itself"
    );
    assert!(shows(&h, "9 of 9 shown"), "the count");
    assert_eq!(problems(&h), Vec::<String>::new(), "parcels");

    // The bar's title opens their settings: the diameter filter.
    let steps = |h: &Harness<'_, MurmelApp>| h.state().session.journal.undo.len();
    let before = steps(&h);
    h.get_by_label("Colours of the spray parcels: diameter")
        .click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the parcels' menu");
    h.get_by_role_and_label(Role::CheckBox, "Only some diameters")
        .click();
    h.run_steps(3);
    let v = h.state().session.display.parcels.clone().unwrap();
    let [lo, hi] = v.diameter.expect("a diameter filter");
    assert!(
        (lo - 1e-5).abs() < 1e-12 && (hi - 9e-5).abs() < 1e-12,
        "{lo} {hi}"
    );
    assert_eq!(steps(&h), before + 1, "one undo step");
    assert!(
        named(&h, "From"),
        "the filter's bounds, the menu still open"
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(3);

    // The row's context menu sizes them by diameter.
    h.get_by_role_and_label(Role::Button, &label)
        .click_secondary();
    h.run_steps(3);
    h.get_by_label("By diameter").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.parcels.as_ref().unwrap().size,
        Size::Diameter
    );
    assert_eq!(steps(&h), before + 2);

    // The size box.
    h.get_by_role_and_label(Role::SpinButton, "Size").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::SpinButton, "Size")
        .type_text("2.5");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.parcels.as_ref().unwrap().scale,
        2.5
    );
    assert_eq!(steps(&h), before + 3);

    // The eye hides them, and shows them again.
    h.get_by_label(&format!("Hide {label}")).click();
    h.run_steps(3);
    assert!(!h.state().session.display.parcels.as_ref().unwrap().enabled);
    assert_eq!(h.state().session.mesh.as_ref().unwrap().surface.parcels, 0);
    h.get_by_label(&format!("Show {label}")).click();
    h.run_steps(3);
    assert!(h.state().session.display.parcels.as_ref().unwrap().enabled);
    assert_eq!(steps(&h), before + 5);

    // A solid colour: no bar of their own.
    h.get_by_label("Colours of the spray parcels: diameter")
        .click();
    h.run_steps(3);
    h.get_by_label("Solid colour").click();
    h.run_steps(3);
    assert!(
        h.state()
            .session
            .display
            .parcels
            .as_ref()
            .unwrap()
            .color
            .is_none()
    );
    assert!(
        !named(&h, "Colours of the spray parcels: diameter"),
        "no bar for a solid colour"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "solid parcels");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// Invariant (the maintainer's card of 2026-11-24: arrows coloured by
/// their own magnitude have a colour bar of their own): the title of the
/// arrows' bar opens a named menu whose style entries change the arrow
/// field's style through `field.style` (the field the arrows show, not
/// the field on the mesh) and whose colouring radio buttons call
/// `arrows.set`; a solid colour drops the bar. Breaks if the menu styles
/// the mesh's field instead, a radio button calls nothing, or the menu
/// loses its names; `vector_arrows_in_the_window` only checks that the
/// bar is there.
#[test]
fn arrows_colour_bar_menu() {
    use murmel_engine::FieldMode;
    use murmel_engine::glyph::ArrowColor;
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    for (tool, input) in [
        (
            "display.color_by",
            serde_json::json!({"by": "field", "field": "pressure"}),
        ),
        ("slice.set", serde_json::json!({"axis": "z"})),
        ("arrows.set", serde_json::json!({})),
    ] {
        let r = h.state_mut().call_envelope(tool, input.clone());
        assert!(r.ok(), "{tool} {input}: {:?}", r.diagnostics);
    }
    h.run_steps(3);
    let bar = "Colours of the arrows: |velocity|";
    assert!(named(&h, bar), "the arrows' colour bar");
    h.get_by_label(bar).click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the arrows' menu");
    h.get_by_label("Banded").click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert_eq!(
        d.style_of("velocity").mode,
        FieldMode::Banded,
        "arrows' field"
    );
    assert_ne!(
        d.style_of("pressure").mode,
        FieldMode::Banded,
        "not the mesh's"
    );
    assert!(named(&h, "Bands"), "the menu stays open with the bands");

    h.get_by_role_and_label(Role::RadioButton, "Solid").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.display.arrows.as_ref().unwrap().color,
        ArrowColor::Solid
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!named(&h, bar), "no bar for solid arrows");
    assert_eq!(problems(&h), Vec::<String>::new(), "solid arrows");
}

/// Invariant (V0.5, quality colouring): coloured by quality, the legend
/// shows a named histogram, and its "Hide cells below" box, its "Worst
/// 10 %" button and the box again set and clear the threshold through
/// `display.threshold`, so fewer cells show and then all of them again.
/// Breaks if the box or the button calls nothing or the surface is not
/// rebuilt; the tool tests do not click, and the name test only checks
/// that the legend has names.
#[test]
fn quality_legend_and_threshold() {
    let mut h = harness();
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "quality", "metric": "skewness"}),
    );
    h.run_steps(3);
    assert!(named_from(&h, "Histogram of "), "the histogram has a name");
    let cells = |h: &Harness<'_, MurmelApp>| h.state().session.mesh.as_ref().unwrap().surface.cells;
    let all = cells(&h);
    assert_eq!(all, 776);
    h.get_by_role_and_label(Role::CheckBox, "Hide cells below")
        .click();
    h.run_steps(3);
    let t = h.state().session.display.threshold.expect("a threshold");
    assert!(cells(&h) < all, "fewer cells at {t}");
    assert!(
        shows(&h, &format!("{} of 776 cells shown", cells(&h))),
        "the count of the cells shown"
    );
    h.get_by_label("Worst 10 %").click();
    h.run_steps(3);
    let worst = h.state().session.display.threshold.expect("a threshold");
    assert_ne!(worst, t, "the worst tenth");
    let shown = cells(&h);
    assert!(shown < all && shown > 0, "{shown}");
    assert_eq!(problems(&h), Vec::<String>::new(), "threshold");
    h.get_by_role_and_label(Role::CheckBox, "Hide cells below")
        .click();
    h.run_steps(3);
    assert_eq!(h.state().session.display.threshold, None);
    assert_eq!(cells(&h), all);
}

/// Invariant (zoom to box, the maintainer's card of 2026-11-25): W arms
/// the rubber band, the next left drag in the viewport zooms into the box
/// instead of orbiting, and the mouse navigates again afterwards (one box
/// per press); Esc drops an armed band; the toolbar button has a name.
/// Breaks if the viewport's navigation takes the drag first, the band
/// stays armed after one box, or W is not bound; the tool test runs the
/// tool, not the pointer and the key.
#[test]
fn zoom_box_by_key_and_drag() {
    let mut h = harness();
    assert!(named(&h, "Zoom to box"), "toolbar button");
    let centre = h.state().viewport_rect.center();
    let cam = h.state().session.camera.clone();
    h.input_mut().events.push(egui::Event::PointerMoved(centre));
    h.run_steps(2);
    h.key_press(egui::Key::W);
    h.run_steps(2);
    assert!(h.state().zoom_armed, "W arms the band");
    drag(
        &mut h,
        centre - egui::vec2(60.0, 40.0),
        egui::vec2(120.0, 80.0),
        6,
    );
    let now = h.state().session.camera.clone();
    assert!(!h.state().zoom_armed, "one box per press");
    assert!(h.state().band.is_none());
    assert!(
        now.distance < 0.5 * cam.distance,
        "zoomed in: {} -> {}",
        cam.distance,
        now.distance
    );
    assert_eq!(
        (now.yaw_deg, now.pitch_deg),
        (cam.yaw_deg, cam.pitch_deg),
        "no orbit"
    );
    // The next drag orbits again.
    drag(&mut h, centre, egui::vec2(40.0, 0.0), 4);
    assert_ne!(
        h.state().session.camera.yaw_deg,
        now.yaw_deg,
        "the drag orbits"
    );
    // Esc drops an armed band.
    h.key_press(egui::Key::W);
    h.run_steps(2);
    assert!(h.state().zoom_armed);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().zoom_armed, "Esc cancels");
}

/// Invariant (orbit styles, asked for on 2027-01-01): the toolbar's list
/// chooses the style and the turning point; with Screen axes a whole drag
/// turns about the axis that pointed up on the screen when the button went
/// down, and the next press takes the axis the screen shows then. Breaks
/// if the window does not hand the axis of the press to `view.orbit` (each
/// step would take a new one, the trackball), keeps the one of the drag
/// before, or the list does not reach the settings; the camera test calls
/// the engine, not the pointer.
#[test]
fn orbit_by_the_screen_axes_of_each_press() {
    let mut h = harness();
    h.get_by_label("Mouse orbit: Screen axes").click();
    h.run_steps(3);
    h.get_by_label("Turntable").click();
    h.run_steps(3);
    assert_eq!(h.state().session.navigation.orbit.key(), "turntable");
    h.get_by_label("Mouse orbit: Turntable").click();
    h.run_steps(3);
    h.get_by_label("Screen axes").click();
    h.run_steps(3);
    h.get_by_label("Mouse orbit: Screen axes").click();
    h.run_steps(3);
    h.get_by_label("Middle of the view").click();
    h.run_steps(3);
    let nav = h.state().session.navigation.clone();
    assert_eq!(nav.orbit.key(), "screen_at_press");
    assert_eq!(nav.orbit_pivot.key(), "view");
    assert_eq!(problems(&h), Vec::<String>::new());
    let start = serde_json::json!({"yaw_deg": 20.0, "pitch_deg": 50.0, "roll_deg": 30.0});
    h.state_mut().call("view.set_camera", start);
    h.run_steps(3);
    let centre = h.state().viewport_rect.center();
    let target = h.state().session.camera.target;
    let mut axes = Vec::new();
    for by in [egui::vec2(120.0, 90.0), egui::vec2(-60.0, 110.0)] {
        let up = h.state().session.camera.basis().1;
        drag(&mut h, centre, by, 8);
        let (right, now) = h.state().session.camera.basis();
        assert!(now.dot(up) < 0.99, "tilted");
        // The axis still stands upright on the screen: no roll about it.
        assert!(right.dot(up).abs() < 1e-6, "rolled {}", right.dot(up));
        axes.push(up);
    }
    assert!(axes[0].dot(axes[1]) < 0.99, "the second press took its own");
    assert_eq!(
        h.state().session.camera.target,
        target,
        "middle of the view"
    );
    assert!(h.state().orbit_axis.is_none(), "let go");
}

/// Invariant (the maintainer's ask of 2027-01-01): an orbit turns about
/// what the pointer shows, so over a slice inside the faded geometry
/// about the slice, not about the wall in front of it. Breaks if the
/// window asks for the nearest face of all; the tool test does not know
/// what the window asks.
#[test]
fn an_orbit_turns_about_the_slice_under_the_pointer() {
    let mut h = harness();
    let app = h.state_mut();
    app.call("slice.set", serde_json::json!({"axis": "y"}));
    app.call("view.standard", serde_json::json!({"view": "front"}));
    h.run_steps(8);
    let app = h.state_mut();
    let b = app.session.scene_bounds();
    let p = app.pivot_at(Some([0.3, 0.1])).unwrap();
    assert!((p[1] - b.center()[1]).abs() < 1e-6, "{p:?}");
    assert!((p[0] - b.center()[0]).abs() > 1e-6, "under the pointer");
}

/// Invariant (configurable shortcuts, the maintainer's cards of
/// 2026-11-25): in the shortcut editor a key is recorded by pressing it,
/// saved to [keys] in settings.toml and runs its command at once; a key
/// another command has stops at a warning naming it, and only Replace
/// moves it; a mouse input another binding has stops at a warning too,
/// and Cancel leaves the bindings as they were; the editor has no
/// unnamed controls. Breaks if recording lets the key run a command,
/// the window keeps the old table after a change, or a clash is applied
/// without asking; the tool test checks the tool, not the window.
#[test]
fn shortcut_editor_records_and_warns() {
    let dir = std::env::temp_dir().join(format!("murmel-app-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = harness();
    h.state_mut().session.config_dir = Some(dir.clone());
    h.state_mut().open_bindings(crate::shortcuts::Tab::Keys);
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "keys tab");
    // Record Shift + U for Fit view (a free key).
    h.get_by_label("Add a key to Fit view").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::U);
    h.run_steps(3);
    // SpaceMouse2 is Fit view's too: the SpaceMouse's right button.
    assert_eq!(
        h.state().keys_of("view.fit"),
        ["F", "SpaceMouse2", "Shift+U"]
    );
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert_eq!(
        st.keys.get("view.fit").unwrap(),
        &["F", "SpaceMouse2", "Shift+U"]
    );
    // The new key fits the view at once (the editor stays open).
    h.state_mut()
        .call("view.zoom", serde_json::json!({"factor": 0.3}));
    h.run_steps(2);
    let d = h.state().session.camera.distance;
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::U);
    h.run_steps(30);
    assert!(
        h.state().session.camera.distance > 2.0 * d,
        "Shift + U fits"
    );
    // W is Zoom to box: a warning, nothing moves until Replace. (The
    // pointer leaves the row first: the tooltip of the new key's button
    // would cover Add key.)
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(1430.0, 890.0)));
    h.run_steps(3);
    h.get_by_label("Add a key to Fit view").click();
    h.run_steps(2);
    h.key_press(egui::Key::W);
    h.run_steps(3);
    assert!(!h.state().zoom_armed, "a recorded key runs nothing");
    let clash = h.state().bindings.as_ref().unwrap().clash.clone().unwrap();
    assert_eq!(
        (clash.key.as_str(), clash.others.clone()),
        ("W", vec!["Zoom to box (rubber band)".to_string()])
    );
    assert_eq!(h.state().keys_of("window.zoom_box"), ["W"]);
    h.get_by_label("Replace").click();
    h.run_steps(3);
    assert_eq!(
        h.state().keys_of("view.fit"),
        ["F", "SpaceMouse2", "Shift+U", "W"]
    );
    assert!(h.state().keys_of("window.zoom_box").is_empty());
    // Reset all puts the built-in keys back.
    h.get_by_label("Reset all keys").click();
    h.run_steps(3);
    assert_eq!(h.state().keys_of("window.zoom_box"), ["W"]);
    assert!(h.state().session.keys.is_empty());
    // Mouse: give the second binding the first one's input; Cancel.
    h.state_mut().open_bindings(crate::shortcuts::Tab::Mouse);
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "mouse tab");
    let before = h.state().session.navigation.clone();
    let mut draft = before.bindings.clone();
    draft[1].gesture = draft[0].gesture;
    draft[1].button = draft[0].button;
    draft[1].mods = draft[0].mods;
    h.state_mut().apply_mouse_for_test(draft, 1);
    h.run_steps(3);
    assert!(h.state().bindings.as_ref().unwrap().mouse_clash.is_some());
    assert_eq!(h.state().session.navigation, before, "nothing applied yet");
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(h.state().bindings.as_ref().unwrap().mouse_clash.is_none());
    assert_eq!(h.state().session.navigation, before);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: the menu bar opens its menus by name, an item runs its
/// command, Undo names the step it undoes, and an item that cannot work
/// without a mesh is greyed out once the mesh is closed. Breaks when the
/// bar stops drawing the table of murmel-tools, an item no longer
/// reaches its command, Undo loses its step name, or a greyed item still
/// runs. The table test in murmel-tools checks only the data.
#[test]
fn menu_bar_runs_commands() {
    let mut h = harness();
    // Click the menu item whose name starts with `start` (the key shown
    // beside it may be part of the name).
    let click = |h: &mut Harness<'_, MurmelApp>, start: &str| {
        let start = start.to_string();
        h.get_by(move |n| {
            n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with(&start))
        })
        .click();
        h.run_steps(3);
    };
    let yaw = |h: &Harness<'_, MurmelApp>| h.state().session.camera.yaw_deg;
    let before = yaw(&h);
    h.state_mut().call(
        "view.orbit",
        serde_json::json!({"yaw_deg": 30.0, "pitch_deg": 0.0}),
    );
    h.run_steps(2);
    assert_ne!(yaw(&h), before);
    // Edit ▸ Undo names the orbit and takes it back.
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Edit"))
        .click();
    h.run_steps(3);
    click(&mut h, "Undo Orbit");
    assert!(
        (yaw(&h) - before).abs() < 1e-9,
        "Undo walked back the orbit"
    );
    // File ▸ Close mesh closes it; then Fit view is greyed out.
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("File"))
        .click();
    h.run_steps(3);
    click(&mut h, "Close mesh");
    assert!(h.state().session.mesh.is_none(), "Close mesh ran");
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("View"))
        .click();
    h.run_steps(3);
    let fit = h.get_by(|n| {
        n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("Fit view"))
    });
    assert!(fit.accesskit_node().is_disabled(), "Fit view needs a mesh");
    assert_eq!(problems(&h), Vec::<String>::new());
}

/// Invariant: a control's tip names it and says what it does after a
/// moment, shows more of its help page after a longer rest or at once
/// with Shift, and starts over when the pointer comes back. Breaks if the
/// rich tip never came, came at once without Shift, or stayed rich on
/// the next visit.
#[test]
fn tips_grow_with_rest_and_shift() {
    let mut h = harness();
    let fit = h.state().i18n.tr("toolbar-fit");
    // The tip drawn in the last frame: its title and whether it is rich.
    let shown = |h: &mut Harness<'_, MurmelApp>| {
        let slot = egui::Id::unique(crate::tips::SHOWN);
        h.ctx
            .data_mut(|d| d.remove_temp::<crate::tips::Shown>(slot));
        h.step();
        h.ctx
            .data(|d| d.get_temp::<crate::tips::Shown>(slot))
            .map(|s| {
                assert_eq!(s.title, "Fit view");
                assert_eq!(s.page, Some("fit-zoom"));
                s.rich
            })
    };
    let hover_fit = |h: &mut Harness<'_, MurmelApp>| {
        let f = fit.clone();
        h.get_by(move |n| n.role() == Role::Button && n.label().as_deref() == Some(&f))
            .hover();
    };
    hover_fit(&mut h);
    h.run_steps(2);
    assert_eq!(shown(&mut h), Some(false), "the quick tip");
    h.run_steps(5);
    assert_eq!(shown(&mut h), Some(true), "rich after a rest");
    // Away and back: quick again; Shift makes it rich at once.
    h.hover_at(egui::pos2(700.0, 450.0));
    h.run_steps(2);
    assert_eq!(shown(&mut h), None, "the tip closed");
    hover_fit(&mut h);
    h.run_steps(2);
    assert_eq!(shown(&mut h), Some(false), "quick again");
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    assert_eq!(shown(&mut h), Some(true), "Shift shows more");
    assert_eq!(problems(&h), Vec::<String>::new());
}

/// Invariant: F1 on a tip opens its page in the Help panel, F1 with no
/// tip opens the contents or closes the panel, a page's links and Back
/// walk the manual, search finds pages by their words, and a page's
/// commands run from it. Breaks if F1 still opened the shortcut sheet,
/// the panel lost its way back, or a page could not be reached.
#[test]
fn f1_enters_the_manual() {
    let mut h = harness();
    let page = |h: &Harness<'_, MurmelApp>| h.state().help_view.as_ref().map(|v| v.page);
    h.key_press(egui::Key::F1);
    h.run_steps(2);
    assert_eq!(page(&h), Some(None), "F1: the contents");
    assert!(named(&h, "Help"), "the pane has a name");
    assert_eq!(problems(&h), Vec::<String>::new(), "the contents");
    h.get_by(|n| n.role() == Role::Link && n.label().as_deref() == Some("Clip planes"))
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(page(&h), Some(Some("clip")));
    assert_eq!(problems(&h), Vec::<String>::new(), "a page");
    // Its commands run from the page.
    let on = |h: &Harness<'_, MurmelApp>| h.state().session.display.clip().is_some();
    assert!(!on(&h));
    h.get_by(|n| {
        n.role() == Role::Button
            && n.label().is_some_and(|l| l.starts_with("Clip normal to X"))
            && pane_of(n).as_deref() == Some("Help")
    })
    .click_accesskit();
    h.run_steps(2);
    assert!(on(&h), "the page's command ran");
    h.get_by_label("Back").click_accesskit();
    h.run_steps(2);
    assert_eq!(page(&h), Some(None), "Back: the contents");
    h.get_by_label("Search the manual")
        .type_text("streamline seed");
    h.run_steps(2);
    assert!(
        h.query_by(|n| n.role() == Role::Link && n.label().as_deref() == Some("Streamlines"))
            .is_some()
    );
    h.key_press(egui::Key::F1);
    h.run_steps(2);
    assert_eq!(page(&h), None, "F1 again closes it");
    // F1 on a tip: its page.
    let fit = h.state().i18n.tr("toolbar-fit");
    h.get_by(move |n| n.role() == Role::Button && n.label().as_deref() == Some(&fit))
        .hover();
    h.run_steps(3);
    h.key_press(egui::Key::F1);
    h.run_steps(2);
    assert_eq!(page(&h), Some(Some("fit-zoom")), "F1 on the Fit tip");
}

/// Invariant: File ▸ Page setup opens a window whose controls all have
/// names, and a choice there changes the page of Print and Export PDF at
/// once. Breaks if the window's choices did not reach settings.set_page.
#[test]
fn page_setup_from_the_file_menu() {
    let mut h = harness();
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("File"))
        .click();
    h.run_steps(3);
    h.get_by(|n| {
        n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("Page setup"))
    })
    .click();
    h.run_steps(3);
    assert!(named(&h, "Paper"), "the paper box");
    assert_eq!(problems(&h), Vec::<String>::new());
    h.get_by_label("Portrait").click();
    h.run_steps(2);
    assert_eq!(
        h.state().session.page.orientation,
        murmel_engine::settings::Orientation::Portrait
    );
}

/// Invariant: the title bar names the tool that wrote the open file, an
/// OpenFOAM case opened by a drop (or Open recent) is tagged imported and
/// the status bar says so, and our own files get no such note. Breaks if
/// an import could slip in looking like one of our files (the
/// maintainer's cards of 2026-11-25).
#[test]
fn imported_files_are_tagged() {
    let mut h = harness();
    assert!(h.query_by_label("· KoflCraft").is_some(), "the channel");
    assert!(h.state().notice.is_none(), "ours: no note");
    let case = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/openfoam/channel_binary");
    h.state_mut().open_path(case);
    h.run_steps(3);
    assert!(h.query_by_label("· OpenFOAM, imported").is_some());
    assert_eq!(
        h.state().notice.as_deref(),
        Some("Imported channel_binary (OpenFOAM)")
    );
    assert!(
        h.query_by_label("Imported channel_binary (OpenFOAM)")
            .is_some()
    );
}

/// Invariant: on a result with only time means (a FoehnCraft
/// statistics file) the Derived fields window starts on the mean flow:
/// its rows read "Mean Vorticity" and compute `mean_vorticity` from
/// `mean_velocity`; the switch goes back to the instantaneous flow and
/// a right-click keeps the choice as your default; the Statistics group
/// lists its quantities. Every control is named. Breaks when the switch
/// does not reach the recipe.
#[test]
fn mean_flow_and_statistics_from_the_window() {
    use murmel_engine::defaults::Kind;
    let dir = std::env::temp_dir().join(format!("murmel-window-means-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    let (mesh, mut results) = murmel_mesh::read_results(&plain).unwrap();
    let n = mesh.cell_count();
    results
        .fields
        .retain(|f| !f.name.starts_with("velocity") && f.name != "pressure");
    for (name, v) in [
        ("mean_velocity_x", 1.0),
        ("mean_velocity_y", 0.0),
        ("mean_velocity_z", 0.0),
        ("rms_velocity_x", 0.2),
        ("rms_velocity_y", 0.1),
        ("rms_velocity_z", 0.1),
    ] {
        results.fields.push(murmel_mesh::field::Field {
            name: name.into(),
            unit: Some("m/s".into()),
            location: murmel_mesh::Location::Cell,
            components: 1,
            values: vec![v; n],
        });
    }
    let path = dir.join("statistics.vtkhdf");
    murmel_mesh::blocks::write_blocked(&path, &mesh, &results, n).unwrap();
    let mut h = harness();
    h.state_mut().session.config_dir = Some(dir.clone());
    h.state_mut().open_path(path);
    h.run_steps(3);
    h.state_mut().open_derived();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the mean flow");
    assert_eq!(h.state().derived.mean, Some(true));
    h.get_by_label("Compute Mean Vorticity").click();
    h.run_steps(3);
    let s = &h.state().session;
    assert!(s.fields().unwrap().recipe("mean_vorticity").is_some());
    assert_eq!(
        s.display.field.as_ref().map(|c| c.name.as_str()),
        Some("mean_vorticity"),
        "computed and shown"
    );
    // The choice kept as your default.
    h.get_by_label("mean flow (statistics)").click_secondary();
    h.run_steps(2);
    h.get_by_label("Save Of the mean flow as your default")
        .click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.defaults.get(Kind::Derived, "mean"),
        Some(&serde_json::json!(true))
    );
    h.get_by_label("instantaneous flow").click();
    h.run_steps(3);
    assert_eq!(h.state().derived.mean, Some(false));
    assert!(named(&h, "Compute Vorticity"));
    // The statistics group.
    h.get_by_label("Statistics").click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "statistics");
    h.get_by_label("Compute Resolved kinetic energy").click();
    h.run_steps(3);
    assert!(
        h.state()
            .session
            .fields()
            .unwrap()
            .recipe("resolved_kinetic_energy")
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window with the KoflCraft unit box STL open (12 facets, one
/// patch per named solid or `surface`).
fn stl_harness() -> Harness<'static, MurmelApp> {
    stl_harness_of("box-binary.stl")
}

fn stl_harness_of(file: &str) -> Harness<'static, MurmelApp> {
    let stl = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/stl")
        .join(file);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app.open_path(stl.clone());
            app
        });
    h.run_steps(3);
    h
}

/// Invariant (patch picking plan, phase 3): Shift + B starts the pick
/// mode on a surface model and opens the patch panel; a click on a face
/// opens the name popup with the next free name selected, so typing
/// replaces it and a name holding a role sets that role; Enter makes the
/// patch through patch.select_plane; Ctrl + Z steps it back while the
/// editor is open (patch.undo, not the journal); Esc drops a popup and
/// then stops the mode. Every control of the popup and the panel has a
/// name, and the panel is its own F6 region. Breaks if a click in the
/// mode picks instead, the popup's name is not replaced by typing, Undo
/// goes to the journal, or Esc clears the selection first.
#[test]
fn patch_pick_mode_names_a_face() {
    use murmel_mesh::PatchRole;
    let mut h = stl_harness();
    assert!(h.state().patch_surface(), "the box is a surface model");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
    h.run_steps(2);
    assert!(
        h.state().patching.is_some(),
        "Shift + B starts the pick mode"
    );
    assert!(h.state().show_prepare, "and the Prepare for meshing panel");
    assert_eq!(
        h.state().session.display.color_by,
        murmel_engine::ColorBy::Patch
    );
    assert!(shows(&h, "PREPARE FOR MESHING"), "the panel");
    assert_eq!(problems(&h), Vec::<String>::new(), "patch panel");

    // A click on the box: the popup, its plane is one side (2 facets).
    let c = h.state().viewport_rect.center();
    click(&mut h, c, egui::Modifiers::NONE);
    h.run_steps(2);
    let p = h.state().patching.as_ref().unwrap();
    let popup = p.popup.as_ref().expect("a click opens the name popup");
    assert_eq!(popup.name, "inlet");
    assert_eq!(popup.role, PatchRole::Inlet);
    assert_eq!(p.preview.as_ref().map(|v| v.count), Some(2));
    assert!(
        h.state().session.display.selection.is_empty(),
        "a click in the mode does not pick"
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "name popup");
    h.get_by_role_and_label(Role::TextInput, "Name")
        .type_text("outlet_main");
    h.run_steps(2);
    let popup = h.state().patching.as_ref().unwrap().popup.as_ref().unwrap();
    assert_eq!(popup.name, "outlet_main", "typing replaces the default");
    assert_eq!(popup.role, PatchRole::Outlet, "the name sets the role");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().patching.as_ref().unwrap().popup.is_none());
    let names = |h: &Harness<'_, MurmelApp>| -> Vec<(String, PatchRole)> {
        let m = h.state().session.mesh.as_ref().unwrap();
        m.mesh
            .patches
            .iter()
            .map(|p| (p.name.clone(), p.role))
            .collect()
    };
    assert!(
        names(&h).contains(&("outlet_main".into(), PatchRole::Outlet)),
        "{:?}",
        names(&h)
    );
    assert_eq!(h.state().last_patch_role, PatchRole::Outlet);
    assert!(named(&h, "outlet_main, Outlet, 2 facets"), "panel row");

    // Ctrl + Z steps the patch edit back.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert!(
        !names(&h).iter().any(|(n, _)| n == "outlet_main"),
        "{:?}",
        names(&h)
    );

    // Esc drops a popup, then stops the mode.
    click(&mut h, c, egui::Modifiers::NONE);
    h.run_steps(2);
    let popup = h.state().patching.as_ref().unwrap().popup.as_ref();
    assert_eq!(
        popup.map(|p| p.name.as_str()),
        Some("outlet"),
        "role named last"
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().patching.as_ref().unwrap().popup.is_none());
    assert_eq!(names(&h).len(), 1, "the pick was not taken");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().patching.is_none(), "Esc stops the pick mode");
}

/// Invariant (PM-17): an STL with something to heal opens at the Heal
/// step, which lists the item with its repairs; J outlines it, Auto has
/// nothing safe to do for a hole, and a click on its proposed repair
/// closes it as an opening, after which nothing is left; Ctrl + Z brings
/// the hole back and stays at the step. Every control has a name. Breaks
/// if the list is not read again after a repair, a button sends another
/// item, or J walks the small features here.
#[test]
fn heal_step_closes_a_hole() {
    use murmel_engine::prepare::Step;
    let mut h = stl_harness_of("box-open.stl");
    assert_eq!(h.state().prepare_step, Step::Heal);
    assert!(named(&h, "Step 1 of 5: Heal, stops the mesh"));
    assert_eq!(problems(&h), Vec::<String>::new(), "a hole listed");
    h.key_press(egui::Key::J);
    h.run_steps(3);
    let shown =
        |h: &Harness<'_, MurmelApp>| (h.state().session.display.heal.as_ref()).map(|d| d.number);
    assert_eq!(shown(&h), Some(1));
    h.get_by_role_and_label(Role::Button, "close as an opening")
        .click();
    h.run_steps(3);
    assert!(named(&h, "Step 1 of 5: Heal, done"));
    assert!(shows(
        &h,
        "Nothing to heal: one closed shell, wound outwards."
    ));
    assert_eq!(shown(&h), None);
    let patches =
        |h: &Harness<'_, MurmelApp>| h.state().session.mesh.as_ref().unwrap().mesh.patches.len();
    let healed = patches(&h);
    assert_eq!(problems(&h), Vec::<String>::new(), "healed");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(patches(&h), healed - 1, "Ctrl + Z");
    assert_eq!(h.state().prepare_step, Step::Heal);
}

/// Invariant (PM-22): the Heal step's slice through a surface: *inside*
/// draws it and says that the open mouth is in doubt, the axis and
/// *distance* change only what they name, closing the hole takes the doubt
/// away on the same plane, and *off* takes the slice away. Every control
/// has a name. Breaks if a button resets the plane, or the text stays that
/// of the broken surface.
#[test]
fn heal_step_shows_what_is_solid() {
    use murmel_engine::solid::Show;
    let mut h = stl_harness_of("box-open.stl");
    let press = |h: &mut Harness<'_, MurmelApp>, name: &str| {
        h.get_by_role_and_label(Role::Button, name).scroll_to_me();
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, name).click();
        h.run_steps(3);
        (h.state().session.display.solid.as_ref()).map(|d| (d.plane.axis, d.plane.show))
    };
    let clean = "Nothing on this plane is in doubt.";
    assert!(shows(&h, "What the solver takes as solid"));
    assert_eq!(press(&mut h, "inside"), Some((2, Show::Inside)));
    assert_eq!(press(&mut h, "y"), Some((1, Show::Inside)));
    assert!(!shows(&h, clean), "the open mouth is in doubt");
    assert_eq!(problems(&h), Vec::<String>::new(), "the slice's rows");
    assert_eq!(press(&mut h, "distance"), Some((1, Show::Distance)));
    assert_eq!(problems(&h), Vec::<String>::new(), "the distance's rows");
    assert_eq!(
        press(&mut h, "close as an opening"),
        Some((1, Show::Distance))
    );
    assert!(shows(&h, clean), "closed");
    assert_eq!(press(&mut h, "off"), None);
    assert!(!shows(&h, clean));
}

/// Invariant (PM-23): the panel says what an STL's numbers are,
/// millimetres until another unit is chosen there; choosing metres changes
/// the name of the unit, not the size's numbers, and every
/// control of the row has a name. Breaks if the choice does not reach the model, or
/// the numbers are scaled by it.
#[test]
fn prepare_panel_says_the_unit() {
    use murmel_mesh::units::Units;
    let mut h = stl_harness_of("box-open.stl");
    let unit = |h: &Harness<'_, MurmelApp>| h.state().session.unit();
    let size = |h: &Harness<'_, MurmelApp>| h.state().session.mesh.as_ref().unwrap().mesh.bounds();
    let before = size(&h);
    assert_eq!(unit(&h), Units::Millimetres);
    h.get_by_role_and_label(Role::ComboBox, "Numbers are")
        .click();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the open list");
    h.get_by_label("metres").click();
    h.run_steps(3);
    assert_eq!(unit(&h), Units::Metres);
    assert_eq!(size(&h), before, "the numbers stay");
    assert_eq!(problems(&h), Vec::<String>::new());
}

/// Invariant (Prepare for meshing, the maintainer's cards of
/// 2026-12-10 and 2026-12-11): the panel opens by itself at Patches when
/// a clean STL opens (Heal, step 1, is done then and lists its checks);
/// its step bar names each step with its state; Edges and Small
/// features open and say they wait for the shared crate; Next walks on;
/// Auto in Patches puts the rest into walls; Ctrl + Z and Ctrl + Shift +
/// Z walk the panel's history; Check lists the surface file. Every
/// control has a name. Breaks if the panel does not open on an STL, a
/// step cannot be reached, Auto runs another tool, or Redo goes to the
/// journal instead of the panel.
#[test]
fn prepare_panel_walks_its_steps() {
    use murmel_engine::prepare::Step;
    let mut h = stl_harness();
    assert!(h.state().show_prepare, "an STL opens the panel");
    assert_eq!(h.state().prepare_step, Step::Patches);
    assert!(h.state().patching.is_none(), "but does not start picking");
    assert!(shows(&h, "PREPARE FOR MESHING"));
    assert!(named(&h, "Step 2 of 5: Patches, needs a look"));
    assert_eq!(problems(&h), Vec::<String>::new(), "Patches step");
    // Heal is step 1: on a clean box it is done, and its checks are
    // listed with nothing found.
    h.get_by_label("Step 1 of 5: Heal, done").click();
    h.run_steps(2);
    assert_eq!(h.state().prepare_step, Step::Heal);
    assert!(shows(&h, "Self-intersections"));
    assert!(shows(
        &h,
        "Nothing to heal: one closed shell, wound outwards."
    ));
    assert_eq!(problems(&h), Vec::<String>::new(), "Heal step");
    let edges = "Step 3 of 5: Edges, not run yet";
    h.get_by_label(edges).click();
    h.run_steps(2);
    assert_eq!(h.state().prepare_step, Step::Edges);
    assert!(shows(
        &h,
        "Type the cell size the mesh will have: the proposal depends on it."
    ));
    assert_eq!(problems(&h), Vec::<String>::new(), "Edges step, no lines");
    // Find the lines: the box's twelve edges.
    h.get_by_role_and_label(Role::Button, "Find lines only")
        .click();
    h.run_steps(3);
    let lines = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .display
            .edge_lines
            .lines
            .as_ref()
            .map_or(0, |f| f.lines.len())
    };
    assert!(lines(&h) > 0, "Find lines only");
    // Propose for a cell size typed in the step.
    h.state_mut().lines.cell = "0.1".into();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Propose for this cell size")
        .click();
    h.run_steps(3);
    let st = murmel_engine::prepare::status(&h.state().session);
    let e = st.edges.clone().expect("lines after the proposal");
    assert_eq!(e.cell_size, Some(0.1));
    assert_eq!(e.unmarked, 0, "every line keep or relax");
    // A line selected, then R relaxes it by hand.
    h.state_mut()
        .call("edge.select", serde_json::json!({"lines": [0]}));
    h.run_steps(2);
    assert_eq!(
        problems(&h),
        Vec::<String>::new(),
        "Edges step, a line selected"
    );
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::K);
    h.run_steps(3);
    let st = murmel_engine::prepare::status(&h.state().session);
    assert_eq!(
        st.edges.map(|e| e.by_hand),
        Some(1),
        "Shift + K marks by hand"
    );
    // Undo goes back over the mark.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    let st = murmel_engine::prepare::status(&h.state().session);
    assert_eq!(st.edges.map(|e| e.by_hand), Some(0), "Ctrl + Z");
    h.get_by_role_and_label(Role::Button, "Next").click();
    h.run_steps(2);
    assert_eq!(h.state().prepare_step, Step::SmallFeatures);
    assert_eq!(problems(&h), Vec::<String>::new(), "Small features step");
    h.get_by_label("Step 2 of 5: Patches, needs a look").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Auto").click();
    h.run_steps(3);
    let roles = |h: &Harness<'_, MurmelApp>| -> Vec<String> {
        let m = h.state().session.mesh.as_ref().unwrap();
        m.mesh.patches.iter().map(|p| p.name.clone()).collect()
    };
    assert_eq!(
        roles(&h),
        vec!["walls".to_string()],
        "Auto: the rest is walls"
    );
    assert!(named(&h, "Step 2 of 5: Patches, done"));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(roles(&h), vec!["surface".to_string()], "Ctrl + Z");
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::Z,
    );
    h.run_steps(3);
    assert_eq!(roles(&h), vec!["walls".to_string()], "Ctrl + Shift + Z");
    assert!(named(&h, "Save, unsaved changes"));
    h.get_by_label("Step 5 of 5: Check, needs a look").click();
    h.run_steps(2);
    assert!(shows(&h, "Surface file"));
    assert!(shows(&h, "not saved yet") || shows(&h, "changes not saved"));
    assert!(named(&h, "Problem zones"), "Check shows the zones");
    assert_eq!(problems(&h), Vec::<String>::new(), "Check step");
}

/// Invariant (FS-04, FS-05): a STEP file opens Prepare for meshing at its
/// Flow space step, first of six, with what the file holds and the
/// presets; a preset cuts the faces again on a thread and shows the new
/// count; a typed value goes on top of the preset; Ctrl + Z brings the
/// triangles back and the panel to this step; a patch named before stays.
/// Every control has a name. Breaks if the step is missing for a STEP
/// file, shown for an STL, or the cut never reaches the model.
#[test]
fn flow_space_step_sets_the_resolution() {
    use murmel_engine::prepare::Step;
    use murmel_mesh::step::Preset;
    let mut h = stl_harness_of("../step/valve_block.step");
    assert!(h.state().show_prepare, "a STEP file opens the panel");
    assert_eq!(h.state().prepare_step, Step::FlowSpace);
    assert!(named(&h, "Step 1 of 6: Flow space, done"));
    assert!(shows(&h, "10 (2 cylindrical, 8 flat)"));
    assert_eq!(problems(&h), Vec::<String>::new(), "Flow space step");
    let model = |h: &Harness<'_, MurmelApp>| {
        let m = h.state().session.step_model().unwrap();
        (m.resolution, m.facet_face.len())
    };
    let cut = |h: &mut Harness<'_, MurmelApp>| {
        let start = std::time::Instant::now();
        while h.state().cutting() {
            assert!(start.elapsed().as_secs() < 60, "the cut never came");
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.run_steps(1);
        }
        h.run_steps(2);
    };
    let normal = model(&h);
    assert_eq!(normal.0, Preset::Normal.into());
    h.state_mut().call(
        "patch.rename",
        serde_json::json!({"from": "pin", "to": "stem"}),
    );
    h.get_by_role_and_label(Role::Button, "Fine").click();
    h.run_steps(1);
    assert!(h.state().cutting(), "the cut runs on a thread");
    cut(&mut h);
    let fine = model(&h);
    assert_eq!(fine.0, Preset::Fine.into());
    assert!(fine.1 > normal.1);
    let text = format!("{} triangles, at most", crate::i18n::count(fine.1));
    assert!(
        h.query_all_by(|n| n.value().is_some_and(|v| v.starts_with(&text)))
            .count()
            > 0,
        "{text}"
    );
    let names = |h: &Harness<'_, MurmelApp>| -> Vec<String> {
        let m = h.state().session.mesh.as_ref().unwrap();
        m.mesh.patches.iter().map(|p| p.name.clone()).collect()
    };
    assert_eq!(names(&h), ["block", "stem"]);
    // an own angle on top of the preset
    h.get_by_label("Own values, on top of the preset").click();
    h.run_steps(8);
    let angle = "Largest angle (°)";
    h.get_by_role_and_label(Role::TextInput, angle).focus();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, angle)
        .type_text("2");
    h.run_steps(1);
    h.get_by_role_and_label(Role::Button, "Cut with these values")
        .click();
    h.run_steps(1);
    cut(&mut h);
    let own = model(&h);
    assert_eq!(
        (own.0.preset, own.0.angle_deg),
        (Preset::Fine, Some(2.0)),
        "{:?}",
        h.state().error
    );
    assert!(own.1 > fine.1);
    assert_eq!(problems(&h), Vec::<String>::new(), "own values");
    h.get_by_label("Step 2 of 6: Heal, done").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(model(&h), fine, "Ctrl + Z");
    assert_eq!(h.state().prepare_step, Step::FlowSpace, "at its step");
}

/// Invariant (FS-09 to FS-14, FS-18): on a pipe bend drawn as metal the step's
/// Auto lists the inlet and the outlet and says that they close the space;
/// with one removed the hole is listed, and its Opening button marks it
/// again; a name and a duct typed in the row reach the flow space; the
/// button makes the space the model, and the Check step counts it; in the
/// pick mode a click on the rim of an opening marks it, and Esc stops the
/// mode. Every control has a name of its own. Breaks when a row edits
/// another opening, or the pick mode clicks through to the selection.
#[test]
fn flow_space_step_marks_the_openings() {
    let mut h = stl_harness_of("../step/flanged_elbow.step");
    h.get_by_role_and_label(Role::Button, "Auto").click();
    h.run_steps(3);
    let flow = |h: &Harness<'_, MurmelApp>| h.state().session.flow_facts().unwrap();
    let opened = |h: &Harness<'_, MurmelApp>| -> Vec<String> {
        flow(h).openings.iter().map(|o| o.name.clone()).collect()
    };
    let says = |h: &Harness<'_, MurmelApp>, text: &str| {
        let n = h.query_all_by(|n| n.value().is_some_and(|v| v.starts_with(text)));
        assert!(n.count() > 0, "{text}");
    };
    assert_eq!(opened(&h), ["inlet", "outlet"]);
    says(&h, "Closed: inlet, outlet.");
    assert_eq!(problems(&h), Vec::<String>::new(), "openings marked");

    // the list can be longer than the panel is high
    let press = |h: &mut Harness<'_, MurmelApp>, label: &str| {
        h.get_by_role_and_label(Role::Button, label).scroll_to_me();
        h.run_steps(20);
        h.get_by_role_and_label(Role::Button, label).click();
        h.run_steps(3);
    };
    press(&mut h, "Remove outlet");
    assert_eq!(opened(&h), ["inlet"]);
    says(&h, "The space is still open");
    assert_eq!(problems(&h), Vec::<String>::new(), "a hole left");
    press(&mut h, "Opening");
    assert_eq!(opened(&h), ["inlet", "outlet"]);

    let type_in = |h: &mut Harness<'_, MurmelApp>, label: &str, text: &str| {
        h.get_by_role_and_label(Role::TextInput, label).focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, label)
            .type_text(text);
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
    };
    // measured beside the window, which shows it once it is there
    let volume = |h: &Harness<'_, MurmelApp>| {
        let f = h.state().session.flow_facts_whole().unwrap();
        f.spaces[0].volume.unwrap()
    };
    let plain = volume(&h);
    type_in(&mut h, "Length of the duct at outlet (mm)", "15");
    assert_eq!(flow(&h).openings[1].extend, 0.015);
    assert!(volume(&h) > 1.05 * plain);
    type_in(&mut h, "Name of outlet", "to_pump");
    assert_eq!(opened(&h), ["inlet", "to_pump"]);

    press(&mut h, "Use the flow space");
    assert!(h.state().session.flow_used(), "{:?}", h.state().error);
    assert!(named(&h, "Show the part"));
    assert!(named(&h, "Step 1 of 6: Flow space, done"));
    assert_eq!(problems(&h), Vec::<String>::new(), "flow space used");

    // Marking goes back to the part; the rim of the outlet, seen from there
    press(&mut h, "Mark openings");
    assert!(!h.state().session.flow_used(), "openings are marked on it");
    let rim = flow(&h).openings[1].rim.clone();
    h.state_mut()
        .call("flow.remove", serde_json::json!({"openings": ["to_pump"]}));
    let s = &mut h.state_mut().session;
    s.camera.yaw_deg = rim.out[1].atan2(rim.out[0]).to_degrees();
    s.camera.pitch_deg = rim.out[2].asin().to_degrees();
    s.fit();
    h.run_steps(3);
    let at = {
        let s = &h.state().session;
        let up = s.camera.basis().1.to_array();
        let on = [0, 1, 2].map(|i| rim.centre[i] + 0.5 * rim.diameter * up[i]);
        let m = &s.mesh.as_ref().unwrap().surface;
        let [x, y] = s.camera.projector(m.origin, m.radius, s.aspect())(on).unwrap();
        let r = h.state().viewport_rect;
        egui::pos2(
            r.left() + (x as f32 + 1.0) * 0.5 * r.width(),
            r.top() + (1.0 - y as f32) * 0.5 * r.height(),
        )
    };
    drag(&mut h, at, egui::Vec2::ZERO, 0);
    assert_eq!(opened(&h), ["inlet", "outlet"], "{:?}", h.state().error);
    assert!(h.state().session.display.selection.is_empty());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().flow_picking(), None, "Esc stops the mode");
    h.get_by_label("Step 6 of 6: Check, needs a look").click();
    h.run_steps(2);
    says(&h, "Closed, but the model is still the part");
    assert_eq!(problems(&h), Vec::<String>::new(), "Check step");
}

/// Invariant (FS-15, FS-16): of a tank with a pipe through it, in two
/// halves and with some play, the step's Auto gives two spaces, each with a
/// row for its name; the gaps are listed with the two parts and their
/// width, Close on one answers that one, and the step says how many still
/// wait; a name typed for a space, a material for a part and the kind of
/// all of them reach the choices; a tick taken away leaves the part out;
/// the button makes both spaces the model. Every control has a name of its
/// own. Breaks when a row acts on another gap, space or part.
#[test]
fn flow_space_step_takes_both_sides_of_an_assembly() {
    let mut h = stl_harness_of("../step/loose_pipe.step");
    let flow = |h: &Harness<'_, MurmelApp>| h.state().session.flow_facts().unwrap();
    let says = |h: &Harness<'_, MurmelApp>, text: &str| {
        let n = h.query_all_by(|n| {
            [n.value(), n.label()]
                .iter()
                .flatten()
                .any(|v| v.contains(text))
        });
        assert!(n.count() > 0, "{text}");
    };
    // folded away at first: an assembly can have many
    h.get_by_label("Parts: 4 of 4 taken").click();
    h.run_steps(8);
    assert_eq!(problems(&h), Vec::<String>::new(), "the parts");
    h.get_by_role_and_label(Role::Button, "Auto").click();
    h.run_steps(3);
    let f = flow(&h);
    assert_eq!(f.spaces.len(), 2, "{:?}", f.problem);
    says(&h, "Gaps between the parts: 3, 3 to decide");
    says(&h, "3 gaps between the parts wait");
    assert_eq!(problems(&h), Vec::<String>::new(), "two spaces");

    let press = |h: &mut Harness<'_, MurmelApp>, role: Role, label: &str| {
        h.get_by_role_and_label(role, label).scroll_to_me();
        h.run_steps(20);
        h.get_by_role_and_label(role, label).click();
        h.run_steps(3);
    };
    let type_in = |h: &mut Harness<'_, MurmelApp>, label: &str, text: &str| {
        h.get_by_role_and_label(Role::TextInput, label)
            .scroll_to_me();
        h.run_steps(20);
        h.get_by_role_and_label(Role::TextInput, label).focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, label)
            .type_text(text);
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
    };
    let halves = "pipe_left and pipe_right, 0.1 mm apart";
    press(&mut h, Role::Button, &format!("Close: {halves}"));
    let closed: Vec<bool> = (flow(&h).gaps.iter())
        .map(|g| g.state == murmel_mesh::flow_space::GapState::Close)
        .collect();
    let of_halves: Vec<bool> = (flow(&h).gaps.iter())
        .map(|g| g.parts == ["pipe_left", "pipe_right"])
        .collect();
    assert_eq!(closed, of_halves);
    says(&h, "Gaps between the parts: 3, 2 to decide");
    press(&mut h, Role::Button, "Close all gaps between the parts");
    let left = flow(&h).gaps.iter().filter(|g| g.asks()).count();
    assert_eq!(left, 0, "{:?}", h.state().error);

    type_in(&mut h, "Name of the space fluid_2", "water");
    assert_eq!(flow(&h).spaces[1].name, "water");
    assert_eq!(flow(&h).openings[2].name, "water_inlet");
    type_in(&mut h, "Material of pipe_left", "copper");
    assert_eq!(flow(&h).parts[1].material, "copper");
    assert_eq!(flow(&h).parts[2].material, "");
    type_in(&mut h, "Material of All parts", "steel");
    assert!(flow(&h).parts.iter().all(|p| p.material == "steel"));
    press(&mut h, Role::CheckBox, "A wall patch for every part");
    assert!(!flow(&h).wall_per_part);

    press(&mut h, Role::Button, "Use the flow space");
    assert!(h.state().session.flow_used(), "{:?}", h.state().error);
    assert_eq!(problems(&h), Vec::<String>::new(), "both spaces used");
    press(
        &mut h,
        Role::CheckBox,
        "Take fluid_1 into the model and the file",
    );
    let taken: Vec<bool> = flow(&h).spaces.iter().map(|s| s.taken).collect();
    assert_eq!(taken, [false, true], "{:?}", h.state().error);
    press(&mut h, Role::Button, "Show the part");
    press(&mut h, Role::CheckBox, "float");
    let chosen: Vec<bool> = flow(&h).parts.iter().map(|p| p.chosen).collect();
    assert_eq!(chosen, [true, true, true, false]);
    assert_eq!(problems(&h), Vec::<String>::new(), "a part left out");
}

/// Invariant (problem zones, the maintainer's cards of 2026-12-11): the
/// Check step lists the zones of a surface file kofl proposed, red
/// first, each row named by its number, kind and level; the gap kofl
/// caps reads decided, the ring poor cells likely; the switch turns the
/// zones off in the view through `zone.show`. Every control has a name.
/// Breaks if the list is not in the Check step, a row loses its level,
/// or the switch changes the display behind the tool's back.
#[test]
fn check_step_lists_the_problem_zones() {
    use murmel_engine::prepare::Step;
    let mut h = stl_harness_of("../surface/slotted-chamfered-box-proposed.vtkhdf");
    assert!(h.state().show_prepare, "a surface file opens the panel");
    h.state_mut().prepare_step = Step::Check;
    h.run_steps(3);
    assert!(named(&h, "Problem zones"));
    assert!(shows(&h, "#6 Thin gap: decided"), "the cap");
    assert!(shows(&h, "#5 Narrow face: poor cells likely"), "the ring");
    assert!(h.state().session.display.zones.shown);
    assert_eq!(problems(&h), Vec::<String>::new(), "Check step with zones");
    h.get_by_role_and_label(Role::CheckBox, "Problem zones")
        .click();
    h.run_steps(3);
    assert!(!h.state().session.display.zones.shown, "zone.show off");
}

/// Invariant: the pick mode only starts on a surface model; on a volume
/// mesh Shift + B does nothing. Breaks if the mode would let a click
/// call patch tools that refuse a volume mesh (PATCH005).
#[test]
fn patch_pick_mode_needs_a_surface() {
    let mut h = harness();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
    h.run_steps(2);
    assert!(h.state().patching.is_none());
    // It says why, in the status bar, and the menu item tells it too.
    let notice = h.state().notice.clone().unwrap_or_default();
    assert!(
        notice.starts_with("Picking patches needs a surface model"),
        "{notice}"
    );
    let c = h
        .state()
        .commands
        .iter()
        .find(|c| c.id == "window.define_patches")
        .cloned()
        .unwrap();
    assert!(h.state().applies(&c).is_err());
}

/// Invariant (non-flat pick tools, the maintainer's cards of
/// 2026-11-29): the patch panel has a button per pick tool; Smooth makes
/// a click grow over the cylinder's wall up to its sharp rims, and shows
/// its edge angle; Box makes a plain drag take the facets inside the box
/// (a drag, not an orbit) and opens the name popup; Brush shows its
/// radius. Every control has a name. Breaks if a tool button does not
/// switch the click, the grow crosses the rims, or a drag in Box orbits.
#[test]
fn patch_pick_tools_grow_and_box() {
    let mut h = stl_harness_of("cylinder.stl");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Smooth").click();
    h.run_steps(2);
    assert_eq!(h.state().patch_tool, crate::patching::PatchTool::Smooth);
    h.get_by_role_and_label(Role::Slider, "Edge angle");
    assert_eq!(problems(&h), Vec::<String>::new(), "smooth tool");

    // A click on the cylinder takes its whole wall or one cap, never
    // both: the rims are 90° edges.
    let c = h.state().viewport_rect.center();
    click(&mut h, c, egui::Modifiers::NONE);
    h.run_steps(2);
    let p = h.state().patching.as_ref().unwrap();
    assert!(p.popup.is_some(), "a click opens the name popup");
    let n = p.preview.as_ref().map(|v| v.count);
    // The fixture's 64 segments: 128 wall facets, 64 in each cap.
    let (wall, cap) = (128, 64);
    assert!(n == Some(wall) || n == Some(cap), "{n:?} of {wall} / {cap}");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().patching.is_some(), "Esc drops the popup only");

    // Box: a drag over the whole view takes what faces the camera.
    h.get_by_role_and_label(Role::Button, "Box").click();
    h.run_steps(2);
    let camera = h.state().session.camera.clone();
    let r = h.state().viewport_rect;
    drag(
        &mut h,
        r.left_top() + egui::vec2(20.0, 20.0),
        r.size() - egui::vec2(40.0, 40.0),
        6,
    );
    assert_eq!(
        h.state().session.camera,
        camera,
        "a box drag does not orbit"
    );
    let p = h.state().patching.as_ref().unwrap();
    assert!(p.popup.is_some(), "the box opens the name popup");
    let n = p.preview.as_ref().map_or(0, |v| v.count);
    assert!(n > 0, "the box takes the facets facing the camera");
    assert_eq!(problems(&h), Vec::<String>::new(), "box popup");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // The viewport's right-click menu holds the tools too.
    h.get_all_by_role(Role::Canvas)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.contains("boundary faces"))
        })
        .unwrap()
        .click_secondary();
    h.run_steps(3);
    assert!(
        named(&h, "Stop picking Esc"),
        "the pick mode's context menu"
    );
    let normal = h.get_all_by_role_and_label(Role::Button, "Normal").count();
    assert_eq!(normal, 2, "Normal in the panel and in the menu");
    h.get_all_by_role_and_label(Role::Button, "Normal")
        .last()
        .unwrap()
        .click();
    h.run_steps(3);
    assert_eq!(h.state().patch_tool, crate::patching::PatchTool::Normal);
    assert!(!named(&h, "Stop picking Esc"), "a choice closes the menu");

    h.get_by_role_and_label(Role::Button, "Brush").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Slider, "Radius");
    // A short stroke over the middle paints a few facets, not all.
    drag(&mut h, c - egui::vec2(30.0, 0.0), egui::vec2(60.0, 0.0), 6);
    assert_eq!(h.state().session.camera, camera, "a stroke does not orbit");
    let p = h.state().patching.as_ref().unwrap();
    let n = p.preview.as_ref().map_or(0, |v| v.count);
    assert!(p.popup.is_some() && n > 0 && n < 256, "brush took {n}");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().patching.is_none(), "Esc stops the mode");
}

/// Invariant: the SpaceMouse window has a clean name for every control
/// (each axis's switches say which axis), a click on an axis's Reversed
/// box changes the setting through settings.set_spacemouse, the
/// status bar's badge shows while a SpaceMouse is connected, and the
/// shortcut editor records a SpaceMouse button as a key; a button's
/// picker moves its key to the chosen command, or frees it. Breaks if
/// the window's checkboxes lose their axis names (six "On" boxes a
/// screen reader cannot tell apart) or stop calling the tool.
#[test]
fn spacemouse_window_names_and_switches() {
    let dir = std::env::temp_dir().join(format!("murmel-puck-window-{}", std::process::id()));
    let mut h = harness();
    h.state_mut().session.config_dir = Some(dir.clone());
    h.state_mut().session.spacemouse_device = Some(("driver".into(), String::new()));
    h.state_mut().spacemouse_open = true;
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "spacemouse window");
    assert!(named(&h, "Twist, Reversed"));
    assert!(named(
        &h,
        "SpaceMouse. A SpaceMouse is connected. Click for its settings."
    ));
    assert!(!h.state().session.spacemouse.ry.invert);
    h.get_by_label("Twist, Reversed").click();
    h.run_steps(2);
    assert!(h.state().session.spacemouse.ry.invert);
    assert!(named(&h, "Twist, speed"));
    assert!(named(&h, "Button 1 (left)"));
    // A button's picker moves its key from the command that had it.
    h.state_mut().bind_button(1, Some("view.fit"));
    h.run_steps(2);
    assert_eq!(
        h.state().keys_of("view.fit"),
        ["F", "SpaceMouse2", "SpaceMouse1"]
    );
    assert_eq!(h.state().keys_of("view.standard:home"), ["Home", "R"]);
    h.state_mut().bind_button(1, None);
    h.run_steps(2);
    assert_eq!(h.state().keys_of("view.fit"), ["F", "SpaceMouse2"]);
    assert_eq!(problems(&h), Vec::<String>::new(), "after rebinding");
    // A SpaceMouse button pressed while the shortcut editor records is
    // the key it records.
    h.state_mut().open_bindings(crate::shortcuts::Tab::Keys);
    h.run_steps(2);
    h.get_by_label("Add a key to Fit view").click();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    for buttons in [0b100, 0] {
        h.state_mut().puck_event(
            &ctx,
            murmel_input::Event::State {
                source: murmel_input::Source::Driver,
                raw: [0; 6],
                buttons,
            },
            true,
        );
        h.run_steps(2);
    }
    assert_eq!(
        h.state().keys_of("view.fit"),
        ["F", "SpaceMouse2", "SpaceMouse3"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's report of 2026-12-01: "I only saw the
/// range pulldown, no other entries or manual setup"): the field
/// settings menu shows every range mode at once, Min and Max of the
/// range drawn now, and a colour map list that opens inside the menu.
/// A pulldown inside a menu closed the menu (egui keeps one popup open),
/// so its list never showed. Breaks when a choice inside a menu goes
/// back to a pulldown, or the range rows lose their names.
#[test]
fn field_range_and_map_choices_inside_the_menu() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "pressure"}),
    );
    h.run_steps(3);
    h.get_by_label("Field settings: pressure").click();
    h.run_steps(3);
    for name in [
        "Whole field",
        "Shown cells",
        "Symmetric about zero",
        "Fixed",
        "Min",
        "Max",
    ] {
        assert!(named(&h, name), "{name} in view");
    }
    h.get_by_label("Fixed").click();
    h.run_steps(3);
    assert!(matches!(
        h.state().session.field_style().range,
        murmel_engine::RangeMode::Fixed { .. }
    ));
    assert!(named(&h, "Min"), "the menu stays open with Min and Max");
    // The colour map list opens inside the menu.
    let map = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .find(|l| l.starts_with("Colour map: "))
        .expect("the colour map choice");
    h.get_by_label(&map).click();
    h.run_steps(3);
    assert!(named(&h, "Inferno"), "the colour maps are listed");
    h.get_by_label("Inferno").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.field_style().map.as_deref(),
        Some("inferno")
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "range and map");
}

/// Invariant: a plain S opens the search without typing an S into it,
/// a typed command with a typo runs its tool with its values, and the
/// line is remembered for arrow up; S typed in another text field stays
/// text there. Breaks if S stopped opening the search, leaked into the
/// field, ran while typing elsewhere, or `slice z 0.3` stopped making a
/// slice (the maintainer's cards of 2026-12-01).
#[test]
fn s_opens_search_and_a_typed_command_runs() {
    let mut h = harness();
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().palette.is_some(), "S opens the search");
    assert_eq!(h.state().palette.as_ref().unwrap().query, "");
    h.get_by_role_and_label(Role::SearchInput, "Search")
        .type_text("slcie z 0.3");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(
        h.state().palette.is_none(),
        "Enter ran it and closed the search"
    );
    let slices = &h.state().session.display.slices;
    assert_eq!(slices.len(), 1, "a slice was made");
    assert_eq!(h.state().search_history.lines, ["slcie z 0.3"]);
    // Arrow up on the empty field brings the line back.
    h.key_press(egui::Key::S);
    h.run_steps(3);
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    assert_eq!(h.state().palette.as_ref().unwrap().query, "slcie z 0.3");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().palette.is_none(), "Esc closes");
    // S in the tree's filter is a letter, not the search.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(3);
    h.key_press(egui::Key::S);
    h.run_steps(2);
    assert!(h.state().palette.is_none(), "S while typing is text");
}

/// Invariant: a patch found by name offers its actions, and Enter on
/// one runs it; the search's rows have names and no glyphs. Breaks if
/// tree items left the search or its rows lost their names.
#[test]
fn search_finds_a_patch_and_hides_it() {
    let mut h = harness();
    h.state_mut().open_palette(String::new());
    h.run_steps(2);
    h.get_by_role_and_label(Role::SearchInput, "Search")
        .type_text("inlet");
    h.run_steps(2);
    assert_eq!(problems(&h), Vec::<String>::new(), "search rows");
    let rows: Vec<String> = h
        .root()
        .children_recursive()
        .map(|n| n.accesskit_node())
        .filter(|n| n.role() == Role::ListBoxOption)
        .filter_map(|n| n.label())
        .take(5)
        .collect();
    assert_eq!(
        rows.first().map(String::as_str),
        Some("inlet"),
        "the patch first: {rows:?}"
    );
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let pal = h.state().palette.as_ref().expect("its actions are listed");
    assert_eq!(pal.item.as_ref().map(|i| i.0.as_str()), Some("patch:inlet"));
    h.get_by_role_and_label(Role::SearchInput, "Search")
        .type_text("hide");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().palette.is_none());
    let m = h.state().session.mesh.as_ref().unwrap();
    let inlet = murmel_engine::Item::parse("patch:inlet", &m.mesh).unwrap();
    assert!(
        h.state().session.display.is_hidden(inlet),
        "inlet is hidden"
    );
}

/// Invariant: Tab opens the form of the row's tool, a needed field left
/// empty is named, and Enter runs it with the values typed. Breaks if
/// the form lost its fields or ran without a needed one.
#[test]
fn tab_opens_the_form_and_enter_runs_it() {
    let mut h = harness();
    h.state_mut().open_palette(String::new());
    h.run_steps(2);
    h.get_by_role_and_label(Role::SearchInput, "Search")
        .type_text("threshold 1");
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    let form = h.state().palette.as_ref().and_then(|p| p.form.as_ref());
    assert_eq!(form.map(|f| f.tool), Some("display.threshold"));
    assert_eq!(problems(&h), Vec::<String>::new(), "form");
    // Clear the value: the needed field is named, nothing runs.
    h.state_mut()
        .palette
        .as_mut()
        .unwrap()
        .form
        .as_mut()
        .unwrap()
        .texts
        .insert("value".into(), String::new());
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    let note = h.state().palette.as_ref().and_then(|p| p.note.clone());
    assert_eq!(note.as_deref(), Some("value is needed."));
    assert!(h.state().session.display.threshold.is_none());
    h.get_by_role_and_label(Role::TextInput, "value *").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "value *")
        .type_text("40");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let left = h
        .state()
        .palette
        .as_ref()
        .map(|p| (p.note.clone(), p.form.as_ref().map(|f| f.texts.clone())));
    assert!(left.is_none(), "it ran: {left:?}");
    assert_eq!(h.state().session.display.threshold, Some(40.0));
}

/// Invariant: the Search or ask box and the Settings button at the right
/// of the top row lie inside the window. Breaks if egui's menu bar takes
/// the whole row again, which pushed them, and the file name, out of
/// sight (the maintainer's Mac screenshot, 2026-12-03).
#[test]
fn title_row_buttons_are_in_the_window() {
    let h = harness();
    for name in ["Search or ask", "Settings"] {
        let n = h.get_by_role_and_label(Role::Button, name);
        let r = n.accesskit_node().raw_bounds().expect("drawn");
        assert!(r.x1 <= 1440.0 && r.x0 > 400.0, "{name} at {r:?}");
    }
}

/// Invariant (the maintainer's cards of 2026-12-08, the tree's
/// redesign): the tree has three named group bands, Model, Results and
/// Inspect, that fold their sections away with a click and back; a
/// section's adds sit behind its header's + ("Add to …"), one add acts
/// at once under the add's own name (Add clip plane); and the rows are
/// as tall as Settings says: 22, 26 or 32 points apart. Breaks if a band
/// loses its name or stops folding, an add goes back into the rows, or
/// the rows ignore `settings.set_tree`; no other test measures the tree.
#[test]
fn tree_groups_fold_and_rows_follow_the_setting() {
    let mut h = harness();
    for g in ["Model", "Results", "Inspect"] {
        assert!(named(&h, g), "group band {g}");
    }
    assert!(named(&h, "Add to Slices and surfaces"));
    assert!(named(&h, "Add clip plane (Alt + C)"), "a single add");
    assert!(!named(&h, "Add slice (Alt + S)"), "no add rows");
    results_band(&h).click();
    h.run_steps(3);
    assert!(!named(&h, "Add to Slices and surfaces"), "folded");
    results_band(&h).click();
    h.run_steps(3);
    assert!(named(&h, "Add to Slices and surfaces"), "open again");
    assert_eq!(problems(&h), Vec::<String>::new(), "the tree");

    let pitch = |h: &Harness<'_, MurmelApp>| {
        let top = |name: &str| {
            h.get_by_label(name)
                .accesskit_node()
                .raw_bounds()
                .expect("drawn")
                .y0
        };
        top("Prism, 768 cells") - top("Polyhedron, 8 cells")
    };
    for (rows, points) in [("compact", 22.0), ("roomy", 32.0), ("normal", 26.0)] {
        h.state_mut()
            .call("settings.set_tree", serde_json::json!({ "rows": rows }));
        h.run_steps(3);
        let got = pitch(&h);
        assert!((got - points).abs() < 0.5, "{rows}: rows {got} apart");
    }
}

/// The tree's Results band (the menu bar has a Results menu too).
fn results_band<'a>(h: &'a Harness<'static, MurmelApp>) -> egui_kittest::Node<'a> {
    h.get_by(|n| n.role() == Role::DisclosureTriangle && n.label().as_deref() == Some("Results"))
}

/// Run frames until the chat's assistant is done or waits for an answer.
fn settle_chat(h: &mut Harness<'_, MurmelApp>) {
    for _ in 0..200 {
        h.run_steps(1);
        let c = &h.state().session.chat;
        if !c.busy() || c.waiting().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.run_steps(2);
}

/// Invariant (the chat panel, the maintainer's cards of 2026-12-09):
/// Shift + S opens the Chat pane with its input focused; a typed line
/// sent with Enter runs through the window as tool calls, each an undo
/// step; closing the mesh asks with a card that Enter answers; every
/// control keeps a clean name; the message box is as high after the
/// card as before it. Breaks if the key opens nothing, the
/// panel's actions bypass the chat tools, the window never pumps the
/// assistant's calls, the card's keys go to the input, or the box keeps
/// the card's height; the tool tests
/// run headless, where every question is refused.
#[test]
fn chat_panel_runs_typed_lines() {
    let mut h = harness();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    assert!(h.state().show_chat);
    assert_eq!(focused_pane(&h).as_deref(), Some("Chat"));
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    let steps = h.state().session.journal.undo.len();
    h.get_by_label("Message").type_text("view top; fit");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle_chat(&mut h);
    let tools: Vec<String> = h
        .state()
        .session
        .chat
        .chat()
        .unwrap()
        .entries
        .iter()
        .filter_map(|e| match e {
            murmel_chat::Entry::Call { tool, state, .. } => {
                assert_eq!(*state, murmel_chat::CallState::Finished);
                Some(tool.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(tools, ["view.standard", "view.fit"]);
    assert!(h.state().session.journal.undo.len() > steps);
    // closing the mesh asks first; Enter allows it once
    let send_bottom = |h: &Harness<'static, MurmelApp>| h.get_by_label("Send").rect().bottom();
    let before = send_bottom(&h);
    h.get_by_label("Message").type_text("mesh.close");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle_chat(&mut h);
    assert!(
        h.state().session.chat.waiting().is_some(),
        "{:?} input {:?}",
        h.state().session.chat.chat().map(|c| &c.entries[2..]),
        h.state().chat_state.input
    );
    assert!(named(&h, "Allow once") && named(&h, "Refuse"));
    assert!(h.state().session.mesh.is_some());
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    h.key_press(egui::Key::Enter);
    settle_chat(&mut h);
    assert!(h.state().session.mesh.is_none());
    assert!(!h.state().session.chat.busy());
    // the message box shrinks back once the question is gone (its
    // button row once took all the height left, so the foot measured
    // with the question never shrank)
    h.run_steps(4);
    let after = send_bottom(&h);
    assert!(
        (after - before).abs() < 2.0,
        "Send at {after} after the question, {before} before"
    );
}

/// Invariant: in a window without a mesh or a session the empty chat
/// offers to choose a project folder, by a named button; with a project
/// it is gone. Breaks when a user who starts from an empty window has no
/// visible way to let the assistant write files.
#[test]
fn an_empty_chat_offers_a_project_folder() {
    let mut h = harness();
    h.state_mut().call_envelope("mesh.close", json!({}));
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    let label = "Choose a project folder…";
    assert!(named(&h, label));
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    let e = h.state_mut().call_envelope(
        "chat.set_project",
        json!({"path": env!("CARGO_MANIFEST_DIR")}),
    );
    assert!(e.ok(), "{:?}", e.diagnostics);
    h.run_steps(2);
    assert!(!named(&h, label));
}

/// Invariant (the maintainer's card of 2026-12-09): the chat's title row
/// has a button that moves the chat out of the docked panel into a
/// window of its own, where the same chat goes on (the message box is
/// there, a typed line runs), and the button there docks it again; the
/// command `window.chat_window` does the same. Breaks if the button
/// loses its name, the chat is drawn twice or not at all while it is in
/// its own window, or it cannot come back. No other test leaves the
/// docked panel.
#[test]
fn the_chat_moves_into_its_own_window_and_back() {
    let mut h = harness();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    assert!(h.state().show_chat && !h.state().chat_own);
    h.get_by_label("Move the chat into a window of its own")
        .click();
    h.run_steps(3);
    assert!(h.state().chat_own);
    assert!(h.state().chat_rect.is_none(), "no docked panel beside it");
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    h.get_by_label("Message").type_text("view top");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle_chat(&mut h);
    assert!(
        h.state()
            .session
            .chat
            .chat()
            .is_some_and(|c| c.entries.len() >= 2)
    );
    h.get_by_label("Dock the chat in the window again").click();
    h.run_steps(3);
    assert!(!h.state().chat_own && h.state().show_chat);
    assert!(h.state().chat_rect.is_some());
    // the command opens the chat in its own window from nothing
    h.state_mut().toggle_chat();
    h.run_steps(2);
    assert!(!h.state().show_chat);
    let c = h
        .state()
        .commands
        .iter()
        .find(|c| c.id == "window.chat_window")
        .cloned()
        .expect("the command is in the table");
    let ctx = h.ctx.clone();
    h.state_mut().run_command(&ctx, &c);
    h.run_steps(3);
    assert!(h.state().show_chat && h.state().chat_own);
}

/// Invariant (the maintainer's report of 2026-12-22): with no mesh open,
/// Shift + S, Window > Chat and Window > Chat in a window of its own all
/// open the chat, its message box ready. Breaks if the menu items are
/// greyed out until a mesh is open, or the panel draws only beside a
/// mesh; every other chat test opens the channel first.
#[test]
fn the_chat_opens_without_a_mesh() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app
        });
    h.run_steps(3);
    assert!(h.state().session.mesh.is_none());
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    assert!(h.state().show_chat, "Shift + S opens it");
    assert!(named(&h, "Message"));
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    let own = "Chat in a window of its own";
    for in_own in [false, true] {
        h.state_mut().toggle_chat();
        h.run_steps(2);
        assert!(!h.state().show_chat);
        h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Window"))
            .click();
        h.run_steps(3);
        // the key shown beside an item may be part of its name
        let item = h.get_by(|n| {
            n.role() == Role::Button
                && n.label()
                    .is_some_and(|l| l.starts_with("Chat") && l.starts_with(own) == in_own)
        });
        assert!(!item.accesskit_node().is_disabled(), "own window: {in_own}");
        item.click();
        h.run_steps(3);
        assert!(h.state().show_chat);
        assert_eq!(h.state().chat_own, in_own);
        assert!(named(&h, "Message"));
    }
}

/// Invariant (the maintainer's card of 2026-12-09: keys in the system's
/// keychain): choosing a service that takes a key shows a hidden *API
/// key* field even without a key; *Keep in keychain* keeps it through
/// chat.set_key, the field empties, and Settings in the chat's side panel
/// then shows only the key's last four characters and *Forget* (the
/// field above the message box is there only while the key is missing).
/// Breaks if a keyed service
/// cannot be chosen without its key, the key bypasses the tool, or the
/// whole key is shown. Keys stay in memory: tests never touch the real
/// keychain.
#[test]
fn chat_panel_keeps_an_api_key() {
    murmel_chat::keys::use_memory_store();
    let _ = murmel_chat::keys::forget("openai");
    let mut h = harness();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    let e = h.state_mut().call_envelope(
        "settings.set_chat",
        serde_json::json!({"provider": "openai"}),
    );
    assert!(
        e.ok() || e.diagnostics.iter().all(|d| d.code == "SET001"),
        "{e:?}"
    );
    if std::env::var("OPENAI_API_KEY").is_ok() {
        return;
    }
    h.state_mut().chat_state.providers.clear();
    h.run_steps(2);
    assert!(named(&h, "API key"));
    h.get_by_role_and_label(Role::TextInput, "API key").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "API key")
        .type_text("sk-test-0000wxyz");
    h.run_steps(1);
    h.get_by_label("Keep in keychain").click();
    h.run_steps(3);
    assert_eq!(
        murmel_chat::keys::get("openai")
            .unwrap()
            .map(|(k, _)| k)
            .as_deref(),
        Some("sk-test-0000wxyz")
    );
    assert!(h.state().chat_state.key_input.is_empty());
    assert!(!named(&h, "Keep in keychain"));
    // the docked chat opens wide enough for its side panel (the
    // maintainer's Mac test of 2026-12-10): no button to show it first
    assert!(!named(&h, "Show chats, folders and programs"));
    h.get_by_label("Chat settings").click();
    h.run_steps(2);
    assert!(named(&h, "Forget"));
    assert!(!named_from(&h, "sk-test"));
    let problems_now = problems(&h);
    assert!(problems_now.is_empty(), "{problems_now:?}");
    h.get_by_label("Forget").click();
    h.run_steps(3);
    assert!(murmel_chat::keys::get("openai").unwrap().is_none());
    assert!(named(&h, "Keep in keychain"));
}

/// Invariant: the chat panel's words in the window are the shared
/// crate's English (AGENTS.md: every visible string from murmel.ftl).
/// Breaks when a word is added to murmel_chat::panel::ENGLISH but not to
/// murmel.ftl, or the two drift apart.
#[test]
fn chat_words_are_translated() {
    let i18n = murmel_engine::i18n::I18n::english().unwrap();
    for (k, v) in murmel_chat::panel::ENGLISH {
        assert_eq!(i18n.tr(k), *v, "{k}");
    }
}

/// The recipe of the chat's pictures in MurmelCraft's window (not a
/// check): with `MURMEL_CHAT_PICTURES=<folder>` it draws the window with
/// the chat docked while a call asks first, drawn with wgpu (needs a GPU
/// or lavapipe).
#[test]
fn chat_pictures() {
    let Ok(out) = std::env::var("MURMEL_CHAT_PICTURES") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .wgpu()
        .build_eframe(|cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.show_props = true;
            app.session.config_dir = None;
            app.bridge_path = None;
            app.open_path(channel());
            app
        });
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::S);
    h.run_steps(3);
    h.get_by_label("Message").type_text("view top; fit");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle_chat(&mut h);
    h.get_by_label("Message").type_text("mesh.close");
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    settle_chat(&mut h);
    h.run_steps(4);
    h.render()
        .unwrap()
        .save(out.join("murmel-chat-ask.png"))
        .unwrap();
}

fn right_click(h: &mut Harness<'_, MurmelApp>, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(2);
    h.input_mut().events.push(button(true));
    h.run();
    h.input_mut().events.push(button(false));
    h.run_steps(3);
}

/// Invariant (the maintainer's cards of 2026-12-13): the plane handles
/// and their dashed outline go and come back together, by the lit
/// handle icon on the plane's tree row, by Shift + H, and by "Show
/// handles" in the plane's right-click menu, which opens anywhere on
/// its row (not only on the name) and inside its outline in the
/// viewport; another plane's icon moves the handles to it. Breaks if
/// the outline stays while the handles hide, the icon lights the wrong
/// plane, or the right-click beside the name opens nothing again (what
/// the maintainer found); the tool test does not draw or click.
#[test]
fn plane_handles_switch_in_tree_keys_and_menus() {
    use crate::clip_handle::Target;
    use murmel_engine::Item;
    let mut h = harness();
    h.state_mut()
        .call("clip.set", serde_json::json!({"axis": "x"}));
    h.state_mut()
        .call("slice.set", serde_json::json!({"axis": "z"}));
    h.run_steps(3);
    assert_eq!(h.state().handles_on(), Some(Item::Slice(0)));
    assert_eq!(h.state().clip_spots.len(), 3);
    assert!(!h.state().handle_outline.is_empty(), "the outline shows");
    assert_eq!(problems(&h), Vec::<String>::new(), "handle icons");

    // The lit icon hides both.
    h.get_by_label("Hide the handles of Slice 1: Z").click();
    h.run_steps(3);
    assert!(h.state().session.display.hide_handles);
    assert!(h.state().clip_spots.is_empty(), "no handles");
    assert!(h.state().handle_outline.is_empty(), "no outline");
    assert_eq!(h.state().handles_on(), None);

    // Shift + H brings them back.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::H);
    h.run_steps(3);
    assert!(!h.state().session.display.hide_handles);
    assert_eq!(h.state().clip_spots.len(), 3);

    // The clip plane's icon moves them there.
    h.get_by_label("Move the handles to Clip 1: X · Crinkle")
        .click();
    h.run_steps(3);
    assert_eq!(h.state().handles_on(), Some(Item::Clip(0)));
    assert!(matches!(
        h.state().handle_target(),
        Some((Target::Clip(0), _))
    ));

    // A right-click beside the slice's name opens its menu.
    let row = h.get_by_label("Slice 1: Z").rect();
    right_click(&mut h, egui::pos2(row.right() + 30.0, row.center().y));
    assert!(named(&h, "Show handles"), "the slice's menu");
    assert!(named(&h, "Remove this slice"), "the slice's menu");
    h.get_by_label("Show handles").click();
    h.run_steps(3);
    assert_eq!(h.state().handles_on(), Some(Item::Slice(0)), "moved back");

    // Inside the outline in the viewport: the slice's menu first.
    let ring = h.state().handle_outline.clone();
    let mid = ring.iter().fold(egui::Vec2::ZERO, |a, p| a + p.to_vec2()) / ring.len() as f32;
    right_click(&mut h, mid.to_pos2());
    assert_eq!(h.state().menu_plane, Some(Target::Slice(0)));
    assert!(named(&h, "Show handles"), "the plane's entries");
    let own = h.root().children_recursive().any(|n| {
        n.accesskit_node()
            .label()
            .is_some_and(|l| l.starts_with("Show or hide plane handles"))
    });
    assert!(own, "the viewport's own");
    assert_eq!(problems(&h), Vec::<String>::new(), "the menus");
}

/// Invariant (the slice menu, the maintainer's card of 2026-12-13): the
/// right-click menu of a slice holds named number fields for its
/// offset, normal and series, and Duplicate and "Show only this slice"
/// act on that slice. Breaks if a field loses its name for screen
/// readers or the entries call the wrong slice; the tool test checks
/// what the calls do.
#[test]
fn slice_menu_numbers_duplicate_and_isolate() {
    let mut h = harness();
    h.state_mut()
        .call("slice.set", serde_json::json!({"axis": "x", "count": 3}));
    h.state_mut()
        .call("slice.set", serde_json::json!({"new": true, "axis": "z"}));
    h.run_steps(3);
    let row = h.get_by_label("Slice 1: X · 3 planes").rect();
    right_click(&mut h, egui::pos2(row.right() + 30.0, row.center().y));
    for name in [
        "Offset from the centre",
        "Normal x",
        "Normal y",
        "Normal z",
        "Planes in the series",
        "Spacing",
    ] {
        assert!(named(&h, name), "{name}");
    }
    assert_eq!(problems(&h), Vec::<String>::new(), "the slice menu");
    h.get_by_label("Duplicate the slice").click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert_eq!(d.slices.len(), 3);
    assert_eq!(d.slices[2].normal, d.slices[0].normal);
    assert_eq!(d.slices[2].count, 3);

    let row = h.get_by_label("Slice 2: Z").rect();
    right_click(&mut h, egui::pos2(row.right() + 30.0, row.center().y));
    h.get_by_label("Show only this slice").click();
    h.run_steps(3);
    let on: Vec<bool> = h
        .state()
        .session
        .display
        .slices
        .iter()
        .map(|x| x.enabled)
        .collect();
    assert_eq!(on, [false, true, false]);
}

/// Invariant (the slice menu's results, the maintainer's card of
/// 2026-12-13): on a result with a vector field the slice's menu offers
/// "Arrows on this slice" (which adds the arrows there), "Streamlines
/// from this slice" (a plane of seeds on it) and "Export values to
/// CSV…", every entry named. Breaks if an entry calls the wrong tool or
/// slice, or loses its name; the tool test checks what the calls do.
#[test]
fn slice_menu_results_entries() {
    let mut h = harness();
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut()
        .call("slice.set", serde_json::json!({"axis": "x"}));
    h.run_steps(3);
    let open_menu = |h: &mut Harness<'_, MurmelApp>| {
        let row = h.get_by_label("Slice 1: X").rect();
        right_click(h, egui::pos2(row.right() + 30.0, row.center().y));
    };
    open_menu(&mut h);
    for name in [
        "Arrows on this slice",
        "Streamlines from this slice",
        "Export values to CSV…",
    ] {
        assert!(named(&h, name), "{name}");
    }
    assert_eq!(problems(&h), Vec::<String>::new(), "the results entries");
    h.get_by_label("Arrows on this slice").click();
    h.run_steps(3);
    assert!(h.state().session.display.arrows_shown(), "arrows added");
    open_menu(&mut h);
    h.get_by_label("Streamlines from this slice").click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert_eq!(d.streams.len(), 1);
    assert_eq!(d.streams[0].seed.key(), "plane");
}

/// Invariant: the Porous structure window names every control, with and
/// without a structure, for both families, and its buttons reach the
/// tools: New TPMS lattice shows a gyroid, the family switch makes it a
/// honeycomb, Close ends it. A slider or number box without its label's
/// name, or a button that changes the session itself, fails here; the
/// tool tests do not open the window.
#[test]
fn porous_structure_from_the_window() {
    let mut h = harness();
    h.state_mut().open_porous();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "no structure");
    h.get_by_label("New TPMS lattice").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.porous.as_ref().map(|p| p.family()),
        Some("tpms")
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "a gyroid sheet");
    // docked at the right edge; Detach moves it into a window of its
    // own and Dock brings it back (the maintainer's Mac test of
    // 2026-12-21)
    assert!(h.state().porous.open && !h.state().porous.own);
    h.get_by_label("Detach").click();
    h.run_steps(3);
    assert!(h.state().porous.own);
    assert_eq!(problems(&h), Vec::<String>::new(), "in its own window");
    h.get_by_label("Dock").click();
    h.run_steps(3);
    assert!(!h.state().porous.own && h.state().porous.open);
    h.get_by_label("Honeycomb").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.porous.as_ref().map(|p| p.family()),
        Some("honeycomb")
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "a honeycomb");
    h.get_by_label("Close").click();
    h.run_steps(3);
    assert!(h.state().session.porous.is_none());
    h.get_by_label("Hide").click();
    h.run_steps(3);
    assert!(!h.state().porous.open);
}

/// Invariant: the housing's rows of the panel name every control and
/// reach the tools: Use the open surface puts the lattice into the can
/// open as the mesh, With its housing draws the solid, a port opened
/// lists its use and Feeds A seals it, Take out ends it. Without a
/// surface open the button is off. A row that needs what a structure
/// without a housing has not, or two number boxes of the same name,
/// fails here; the tool tests do not open the window.
#[test]
fn porous_housing_from_the_window() {
    let mut h = harness();
    let can =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/porous/can.stl");
    h.state_mut().call("porous.new", json!({"family": "tpms"}));
    h.state_mut().call("mesh.open", json!({"path": can}));
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "no housing");
    h.get_by_label("Use the open surface").click();
    h.run_steps(3);
    let ports = |h: &Harness<'_, MurmelApp>| {
        let p = h.state().session.porous.as_ref().unwrap();
        p.structure.housing.as_ref().map(|x| x.ports.clone())
    };
    assert_eq!(ports(&h).unwrap().len(), 2);
    assert_eq!(problems(&h), Vec::<String>::new(), "housed");
    h.get_by_label("With its housing").click();
    h.run_steps(3);
    assert!(!h.state().session.display.geometry.shown);
    h.get_by_label("inlet · Inlet").click();
    h.run_steps(10);
    assert_eq!(problems(&h), Vec::<String>::new(), "a port open");
    h.get_by_label("A").click();
    h.run_steps(3);
    assert!(ports(&h).unwrap()[0].seal > 0.0);
    assert_eq!(problems(&h), Vec::<String>::new(), "a port sealed");
    h.get_by_label("Take out").click();
    h.run_steps(3);
    assert_eq!(ports(&h), None);
}

/// Invariant: the grading's rows of the panel name every control and
/// reach the tool: a curve chosen for the walls grades the structure, its
/// end point dragged up makes them thicker there and the arrow keys move
/// it too; the cells have curves along r and z once they go round the
/// axis; a size by formula, which takes a moment to solve, follows a
/// dragged curve only when the drag ends; a second type has its share;
/// a place to measure from adds its name; a refused formula says why and
/// changes nothing; Even everywhere ends it. A point without a name, a
/// curve that moves the wrong number, or a solve on every frame of a
/// drag fails here; the tool tests know nothing of the curves.
#[test]
fn porous_grading_from_the_window() {
    use murmel_engine::porous::mesh_porous::grade::{GradeSpec, ProfileSpec, RangeSpec};
    let mut h = harness();
    h.state_mut().call("porous.new", json!({"family": "tpms"}));
    h.state_mut().open_porous_grading();
    h.run_steps(4);
    assert_eq!(problems(&h), Vec::<String>::new(), "even walls");
    type Window = Harness<'static, MurmelApp>;
    let grade = |h: &Window| -> GradeSpec {
        let p = h.state().session.porous.as_ref().unwrap();
        p.file.zones[p.zone].grade.clone().unwrap_or_default()
    };
    let pick = |h: &mut Window, list: &str, entry: &str| {
        h.get_by_label(list).click();
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, entry).click();
        h.run_steps(3);
    };
    let ends = |p: Option<ProfileSpec>| match p {
        Some(ProfileSpec::Linear(RangeSpec { over, from, to })) => (over, from, to),
        other => panic!("{other:?}"),
    };
    let button = |h: &mut Window, pos, pressed| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    };
    let go = |h: &mut Window, pos| {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        h.run_steps(2);
    };
    let last = |h: &Window, name: &str| {
        let wanted = format!("{name}: 2 ·");
        h.root()
            .children_recursive()
            .find(|n| {
                let l = n.accesskit_node().label();
                l.is_some_and(|l| l.starts_with(&wanted))
                    && n.accesskit_node().role() == Role::Slider
            })
            .map(|n| n.rect().center())
            .unwrap()
    };

    // Walls: a line along z, its far end dragged up.
    pick(&mut h, "Walls: Along z: None", "Linear");
    let (over, from, to) = ends(grade(&h).thickness.unwrap().z);
    assert!(over[0] < over[1] && from == 1.0 && to == 1.5);
    assert_eq!(problems(&h), Vec::<String>::new(), "a curve");
    let at = last(&h, "Walls: Along z");
    go(&mut h, at);
    button(&mut h, at, true);
    for d in [6.0, 14.0, 20.0] {
        go(&mut h, at - egui::vec2(0.0, d));
    }
    let (_, _, dragged) = ends(grade(&h).thickness.unwrap().z);
    assert!(dragged > 1.6, "the drag shows while it goes on: {dragged}");
    button(&mut h, at - egui::vec2(0.0, 20.0), false);
    h.run_steps(2);
    let (same, from, _) = ends(grade(&h).thickness.unwrap().z);
    assert!(same == over && from == 1.0, "only its value moved");
    let r = h.state().session.porous.as_ref().unwrap().graded().unwrap();
    let wall = r.thickness.unwrap();
    assert!(wall.max.value > 1.5 * wall.min.value, "{wall:?}");
    // Reached with the keyboard, a point moves with the arrow keys.
    let before = ends(grade(&h).thickness.unwrap().z).2;
    h.get_by_role_and_label(Role::Slider, "Walls: Along z: 1 · 0")
        .focus();
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(2);
    let moved = ends(grade(&h).thickness.unwrap().z);
    assert!(moved.2 < before && moved.1 == 1.0, "{moved:?}");

    // A formula that names nothing known is refused with its reason.
    let formula = |h: &mut Window, field: &str, text: &str| {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(2);
        h.input_mut().events.push(egui::Event::Text(text.into()));
        h.run_steps(2);
        h.get_by_label(&format!("Apply: {field}")).click();
        h.run_steps(3);
    };
    formula(&mut h, "Walls: Formula", "1 + w");
    assert!(grade(&h).thickness.unwrap().formula.is_none());
    let why = h.state().porous.error.clone().unwrap();
    assert!(
        why.contains('w') && h.state().porous.error_in_grading,
        "{why}"
    );

    // Cells: a line along x; with a formula it follows at the drag's end.
    h.get_by_role_and_label(Role::Button, "Cells").click();
    h.run_steps(3);
    pick(&mut h, "Cells: Along x: None", "Linear");
    formula(&mut h, "Cells: Formula", "1 + 0.1*y/10");
    assert_eq!(h.state().porous.error, None);
    assert!(grade(&h).cell.as_ref().unwrap().formula.is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "cells by formula");
    let old = ends(grade(&h).cell.unwrap().x);
    let at = last(&h, "Cells: Along x");
    go(&mut h, at);
    button(&mut h, at, true);
    for d in [6.0, 14.0] {
        go(&mut h, at - egui::vec2(0.0, d));
    }
    assert_eq!(ends(grade(&h).cell.unwrap().x), old, "not while dragged");
    button(&mut h, at - egui::vec2(0.0, 14.0), false);
    h.run_steps(2);
    assert!(ends(grade(&h).cell.unwrap().x).2 > old.2);

    // Round the axis the curve along x is the one along r.
    h.get_by_label("Whole cells round the z axis").click();
    h.run_steps(3);
    assert_eq!(h.state().porous.error, None);
    let c = grade(&h).cell.unwrap();
    assert!(c.x.is_none() && c.r.is_some());
    assert!(!named(&h, "Cells: Along x: None"));
    assert_eq!(problems(&h), Vec::<String>::new(), "round the axis");

    // A second type, and a place to measure from.
    h.get_by_role_and_label(Role::Button, "Second type").click();
    h.run_steps(3);
    pick(&mut h, "Turns into: None", "Schwarz P");
    assert!(grade(&h).blend.is_some());
    h.get_by_label("Measure from a new place: Point")
        .scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Measure from a new place: Point").click();
    h.run_steps(3);
    h.get_by_label("Names for formulas: x, y, z, r, d_point_1");
    assert_eq!(problems(&h), Vec::<String>::new(), "a second type");

    h.get_by_label("Even everywhere").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Even everywhere").click();
    h.run_steps(3);
    assert_eq!(grade(&h), GradeSpec::default());
    assert!(
        h.state()
            .session
            .porous
            .as_ref()
            .unwrap()
            .graded()
            .is_none()
    );
}

/// Invariant: showing the panel changes nothing: a file whose sizes lie
/// beyond the sliders (cells of 80, a point of a curve almost on the
/// next, a cell factor above the picture) keeps them until the person
/// changes them. A slider or number box that pulls the value it shows
/// into its own range fails here; every other test starts from KoflCraft's
/// starter, which lies inside all of them.
#[test]
fn the_porous_panel_leaves_the_file_as_it_is() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("murmel-porous-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("wide.toml");
    h.state_mut().call("porous.new", json!({"family": "tpms"}));
    h.state_mut()
        .call("porous.set", json!({"cell": 80.0, "wall": 0.5}));
    let grade = json!({
        "thickness": {
            "x": {"kind": "power", "over": [0, 160], "from": 1, "to": 2, "exponent": 30},
            "z": {"kind": "table", "points": [[0, 1], [0.01, 2], [0.02, 12]]},
        },
    });
    h.state_mut().call("porous.grade", grade);
    h.state_mut().call("porous.save", json!({ "path": file }));
    let saved = h.state().session.porous.as_ref().unwrap().file.clone();
    h.state_mut().open_porous_grading();
    for part in [Part::Walls, Part::Cells, Part::Blend] {
        h.state_mut().porous.grading.part = part;
        h.run_steps(4);
        let p = h.state().session.porous.as_ref().unwrap();
        assert_eq!(p.file, saved, "{part:?}");
        assert!(!p.changed);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: the Render settings panel names every control and its
/// buttons reach the tools: Smooth shading switches it off, Floor shows the
/// floor, the up direction is set, Studio sets the light, Chrome every
/// surface's material, Back to matte resets it; it docks
/// at the right, Detach moves it into a window of its own, Dock brings
/// it back and Hide closes it (the maintainer's cards of 2026-12-21). A
/// slider, colour button or list without its label's name, or a button
/// that changes the session itself, fails here; the tool tests do not
/// open the panel.
#[test]
fn render_settings_from_the_panel() {
    use murmel_engine::look::{Environment, Preset};
    let mut h = harness();
    h.state_mut().open_render();
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "head light");
    assert!(h.state().session.look.smooth);
    h.get_by_label("Smooth shading").click();
    h.run_steps(3);
    assert!(!h.state().session.look.smooth);
    h.get_by_label("Up direction Y").click();
    h.run_steps(3);
    assert_eq!(h.state().session.look.up, murmel_engine::look::UpAxis::Y);
    h.get_by_label("Floor").click();
    h.run_steps(3);
    assert!(h.state().session.look.floor.shown);
    assert_eq!(problems(&h), Vec::<String>::new(), "with the floor");
    h.get_by_label("Studio").click();
    h.run_steps(3);
    assert_eq!(h.state().session.look.environment, Environment::Studio);
    assert_eq!(problems(&h), Vec::<String>::new(), "studio");
    // a sky of your own brings its own rows
    let dir = std::env::temp_dir().join(format!("murmel-sky-panel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("evening.hdr");
    murmel_engine::sky::write(&path, [16, 8], &[[1.0, 0.8, 0.6]; 128]).unwrap();
    h.state_mut()
        .call_now("render.set", serde_json::json!({ "sky": path }))
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().session.look.environment, Environment::Sky);
    h.get_by_label("evening.hdr");
    h.get_by_label("Show the sky behind the model").click();
    h.run_steps(3);
    assert!(h.state().session.look.sky_behind);
    assert_eq!(problems(&h), Vec::<String>::new(), "sky");
    h.get_by_label("Studio").click();
    h.run_steps(3);
    // the sun's rows show with a physical light (card 4)
    h.get_by_label("Shadows between the parts").click();
    h.run_steps(3);
    assert!(!h.state().session.look.shadows.sun);
    h.get_by_label("Chrome").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.look.material.preset(),
        Some(Preset::Chrome)
    );
    // a clear body's rows, its colour depth by hand once asked for
    h.get_by_label("Water").click();
    h.run_steps(3);
    let made = |h: &Harness<'_, MurmelApp>| h.state().session.look.material;
    assert_eq!(made(&h).preset(), Some(Preset::Water));
    let auto = "Colour depth by the size of the model";
    h.get_by_role_and_label(Role::CheckBox, auto).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::CheckBox, auto).click();
    h.run_steps(3);
    assert!(made(&h).tint_depth.is_some_and(|d| d > 0.0));
    assert_eq!(problems(&h), Vec::<String>::new(), "a clear body");
    h.get_by_role_and_label(Role::CheckBox, "Clear: bends the light")
        .click();
    h.run_steps(3);
    assert_eq!(made(&h).refraction, None);
    assert!(h.state().render.open && !h.state().render.own);
    h.get_by_label("Detach").click();
    h.run_steps(3);
    assert!(h.state().render.own);
    assert_eq!(problems(&h), Vec::<String>::new(), "in its own window");
    h.get_by_label("Dock").click();
    h.run_steps(3);
    assert!(!h.state().render.own && h.state().render.open);
    // the panel scrolls; the button may lie below what is shown
    h.get_by_label("Back to matte").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Back to matte").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.look.material.preset(),
        Some(Preset::Matte)
    );
    h.get_by_label("Hide").click();
    h.run_steps(3);
    assert!(!h.state().render.open);
}

/// Invariant: Material… is in the menu of the case (its name and its
/// look button) and of an added geometry whatever their look, and opens
/// the Render settings panel on that item. It breaks when the entry is
/// tied to the see-through opacity row again (the maintainer's Mac test
/// of 2026-12-22 found no Material… with an STL shown with faces); the
/// panel's own test opens the panel by itself and never uses a menu.
#[test]
fn material_in_the_menus_of_the_case_and_an_added_geometry() {
    let mut h = harness();
    let stl = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/stl/cylinder.stl"
    );
    h.state_mut()
        .call("geometry.add", serde_json::json!({ "path": stl }));
    h.run_steps(3);
    let look = h.state().session.display.geometry_look();
    assert_ne!(
        look,
        murmel_engine::MeshLook::SeeThrough,
        "the case that hid it"
    );

    let file = channel()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for (row, target) in [(file, "mesh"), ("cylinder.stl".into(), "geometry:1")] {
        h.get_by_role_and_label(Role::Button, &row)
            .click_secondary();
        h.run_steps(3);
        h.get_by_label("Material…").click();
        h.run_steps(3);
        assert!(h.state().render.open, "{row}");
        assert_eq!(h.state().render.target, target, "{row}");
    }
}

/// Invariant: SPH particles work in a window without a mesh: opening a
/// file shows the panel with named controls and the particles' own named
/// colour bar; the walls, the slab and hiding go through `particles.set`
/// (one undo step each); File ▸ Export image applies; removing them
/// leaves the panel with its open button. Breaks if a row of the panel
/// loses its name or calls nothing, or if the bar waited for a mesh; the
/// tool test (`particle_tools_need_no_mesh`) does not click.
#[test]
fn sph_particles_without_a_mesh() {
    let dir = std::env::temp_dir().join(format!("murmel-sph-window-{}", std::process::id()));
    murmel_tools::bench::make_particles(2000, 1, &dir).unwrap();
    let mut h = harness();
    let app = h.state_mut();
    app.call("mesh.close", serde_json::json!({}));
    let path = dir.join("sph/particles_000000.vtkhdf");
    app.call("particles.open", serde_json::json!({ "path": path }));
    h.run_steps(3);
    assert!(h.state().session.mesh.is_none());
    assert_eq!(problems(&h), Vec::<String>::new(), "the panel");
    assert!(
        named_from(&h, "Colour bar of the SPH particles: "),
        "the colour bar"
    );
    let undo = |h: &Harness<'_, MurmelApp>| h.state().session.journal.undo.len();
    let before = undo(&h);
    let view = |h: &Harness<'_, MurmelApp>| {
        let p = h.state().session.particles.as_ref().unwrap();
        p.view().clone()
    };
    h.get_by_role_and_label(Role::CheckBox, "Slab").click();
    h.run_steps(3);
    assert!(view(&h).slab.is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "with a slab");
    h.get_by_label("Liquid surface").click();
    h.run_steps(3);
    assert!(named_from(&h, "Volume drawn "), "the liquid's facts");
    h.get_by_role_and_label(Role::CheckBox, "Tell thin liquid apart")
        .click();
    h.run_steps(3);
    assert!(view(&h).thin);
    h.get_by_label("Material…").click();
    h.run_steps(3);
    assert_eq!(h.state().render.target, "particles");
    h.state_mut().render.open = false;
    h.run_steps(3);
    h.get_by_role_and_label(Role::CheckBox, "Section").click();
    h.run_steps(3);
    assert_eq!(view(&h).form, murmel_engine::particles::Form::Surface);
    assert!(view(&h).section.is_some());
    assert_eq!(problems(&h), Vec::<String>::new(), "with a section");
    assert!(
        named_from(&h, "Colour bar of the SPH particles: "),
        "the surface's bar"
    );
    h.get_by_label("Walls").click();
    h.run_steps(3);
    assert_eq!(view(&h).show, murmel_engine::particles::Show::Wall);
    h.get_by_role_and_label(Role::CheckBox, "Shown").click();
    h.run_steps(3);
    assert!(!view(&h).enabled);
    assert_eq!(undo(&h), before + 6);
    assert!(
        !named_from(&h, "Colour bar of the SPH particles: "),
        "no bar while hidden"
    );
    let export = murmel_tools::commands::commands()
        .into_iter()
        .find(|c| c.id == "window.copy_image")
        .unwrap();
    assert_eq!(h.state().applies(&export), Ok(()));
    h.get_by_label("Remove the SPH particles").click();
    h.run_steps(3);
    assert!(h.state().session.particles.is_none());
    assert!(named(&h, "Open SPH particles…"));
    assert_eq!(problems(&h), Vec::<String>::new(), "the empty panel");
    let _ = std::fs::remove_dir_all(dir);
}

/// The window with the made-up tee of the blocking fixture open, as
/// Prepare ▸ Open blocking… opens it (block.open; its STL is the wall).
fn blocking_harness() -> Harness<'static, MurmelApp> {
    let topo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/blocking/tee/topo.json");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.call("block.open", serde_json::json!({"path": topo.clone()}));
            app
        });
    h.run_steps(3);
    h
}

/// Invariant (Blocking editor M1, the maintainer's go of 2026-12-14):
/// opening a blocking opens the Blocking panel (not Prepare for
/// meshing) as its own F6 region; it names the file, lists the passed
/// check and the blocks; a block row selects its block, the pick filter
/// and the look's buttons call block.filter and block.look, a click in
/// the view picks through block.pick, Close closes the blocking; every
/// control has a name. Breaks if the panel does not open, a control
/// changes the blocking behind the tools' back or loses its name, or a
/// click in the view picks mesh items instead.
#[test]
fn blocking_panel_shows_selects_and_closes() {
    use murmel_engine::blocking::{Filter, Hidden, Pick};
    let mut h = blocking_harness();
    assert!(h.state().show_blocking, "block.open opens the panel");
    assert!(!h.state().show_prepare, "Prepare for meshing stays closed");
    assert!(named(&h, "Blocking"), "its own region");
    assert!(shows(&h, "BLOCKING"));
    assert!(shows(&h, "topo.json · 5 blocks · 24 corners"));
    assert!(named_from(&h, "Passed: "), "the live check");
    assert_eq!(problems(&h), Vec::<String>::new(), "panel open");
    // the list lies below the fold of the panel's scroll area (six
    // tools since M3): scroll it into view as a keyboard user would
    h.get_by_label("Block 1: 6 × 6 × 6 cells").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Block 1: 6 × 6 × 6 cells").click();
    h.run_steps(3);
    let selection = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map(|b| b.selection.clone())
            .unwrap_or_default()
    };
    assert_eq!(selection(&h), vec![Pick::Block(1)], "a row selects");
    assert_eq!(problems(&h), Vec::<String>::new(), "a block selected");
    h.get_by_role_and_label(Role::Button, "Clear")
        .scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Clear").click();
    h.run_steps(3);
    assert!(selection(&h).is_empty(), "Clear");
    h.get_by_label("Edges").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Edges").click();
    h.run_steps(2);
    assert_eq!(
        h.state().session.blocking.as_ref().map(|b| b.filter),
        Some(Filter::Edges)
    );
    h.get_by_label("Off").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Off").click();
    h.run_steps(2);
    assert_eq!(
        h.state().session.blocking.as_ref().map(|b| b.look.hidden),
        Some(Hidden::Off)
    );
    // A click in the middle of the view picks a face of the tee, which
    // is filled with blocks.
    h.state_mut()
        .call("block.filter", serde_json::json!({"filter": "faces"}));
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let r = h.state().viewport_rect;
    click(&mut h, r.center(), egui::Modifiers::NONE);
    let picked = selection(&h);
    assert!(
        !picked.is_empty() && picked.iter().all(|p| matches!(p, Pick::Face(_))),
        "{picked:?}"
    );
    h.get_by_role_and_label(Role::Button, "Close blocking")
        .click();
    h.run_steps(3);
    assert!(h.state().session.blocking.is_none(), "Close");
    assert!(!h.state().show_blocking);
}

/// Invariant (2D blocks in the flat view): opening a blocks.json opens
/// the Blocking panel with the blocks listed; a row and a click in the
/// view select; a primary drag, which orbits elsewhere, moves the view,
/// and a standard view does not turn it: it stays straight to the
/// section. Closing closes the panel. Every control has a name. Breaks if
/// the view turns, the 3D blocking's panel shows, or a click picks a mesh
/// item; the tool tests have no pointer and no panel.
#[test]
fn blocks_of_a_section_stay_flat_in_the_window() {
    use murmel_engine::flat::FlatPick;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/blocking/duct2d/blocks.json");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            // as a file dropped on the window
            app.open_path(path.clone());
            app
        });
    h.run_steps(3);
    assert!(h.state().show_blocking);
    assert!(shows(&h, "blocks.json · 12 blocks · 22 corners"));
    assert_eq!(problems(&h), Vec::<String>::new(), "2D blocks open");
    let selection = |h: &Harness<'_, MurmelApp>| h.state().flat().unwrap().selection.clone();
    let first = h.state().flat().unwrap().blocks[0].cells;
    h.get_by_label(&format!("Block 1: {} × {} cells", first[0], first[1]))
        .click();
    h.run_steps(3);
    assert_eq!(selection(&h), vec![FlatPick::Block(1)], "a row selects");
    assert_eq!(problems(&h), Vec::<String>::new(), "a block selected");

    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let r = h.state().viewport_rect;
    let place = |h: &Harness<'_, MurmelApp>, n: usize| {
        let s = &h.state().session;
        let aspect = (r.width() / r.height()) as f64;
        let at = h.state().flat().unwrap().blocks[n - 1].middle;
        let [x, y] = s.camera.projector([0.0; 3], 1.0, aspect)(at).unwrap();
        r.center() + egui::vec2(0.5 * x as f32 * r.width(), -0.5 * y as f32 * r.height())
    };
    let at = place(&h, 5);
    click(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(selection(&h), vec![FlatPick::Block(5)], "a click selects");

    let straight = |h: &Harness<'_, MurmelApp>| {
        let c = &h.state().session.camera;
        assert!(c.is_orthographic() && (c.to_eye() - glam::DVec3::Z).length() < 1e-9);
    };
    straight(&h);
    let by = egui::vec2(80.0, 40.0);
    drag(&mut h, at, by, 4);
    straight(&h);
    let moved = place(&h, 5) - at;
    assert!((moved - by).length() < 15.0, "the drag moves it: {moved:?}");
    h.state_mut()
        .call("view.standard", serde_json::json!({"view": "right"}));
    h.run_steps(3);
    straight(&h);
    h.get_by_role_and_label(Role::Button, "Close blocking")
        .click();
    h.run_steps(3);
    assert!(h.state().session.flat.is_none() && !h.state().show_blocking);
}

/// Invariant (2D blocks changed in the window): a drag that starts on a
/// corner moves the corner and not the view, as one step, and Ctrl + Z
/// takes it back; Esc lets a dragged corner go where it was; the cells of
/// the selected block are set in the panel, one step when the value is
/// let go. Every control has a name. Breaks if the drag pans, a drag of a
/// value makes a step for each number it passes, or the editor's keys
/// stay with the 3D blocking; the tool tests have no pointer.
#[test]
fn blocks_of_a_section_change_in_the_window() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/blocking/duct2d/blocks.json");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.open_path(path.clone());
            app
        });
    h.run_steps(3);
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let flat = |h: &Harness<'_, MurmelApp>| h.state().flat().unwrap().clone();
    let start = flat(&h);
    let k = start.corners.iter().position(|c| !c.on_wall).unwrap();
    let r = h.state().viewport_rect;
    let place = |h: &Harness<'_, MurmelApp>| {
        let aspect = (r.width() / r.height()) as f64;
        let s = &h.state().session;
        let at = flat(h).corners[k].at;
        let [x, y] = s.camera.projector([0.0; 3], 1.0, aspect)(at).unwrap();
        r.center() + egui::vec2(0.5 * x as f32 * r.width(), -0.5 * y as f32 * r.height())
    };
    let at = place(&h);
    let camera = h.state().session.camera.clone();
    let by = egui::vec2(12.0, 8.0);
    drag(&mut h, at, by, 4);
    assert_eq!(h.state().session.camera, camera, "the view stays");
    assert_eq!(flat(&h).steps(), (1, 0), "one step");
    let off = place(&h) - at - by;
    assert!(off.length() < 1.0, "the corner went along: {off:?} px off");
    assert!(shows(&h, "Changed, not saved yet"));
    assert_eq!(problems(&h), Vec::<String>::new(), "a corner selected");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(flat(&h).corners, start.corners, "taken back");

    // Esc in the middle of a drag
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(2);
    h.input_mut().events.push(button(at, true));
    h.run_steps(2);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(at + by));
    h.run_steps(2);
    assert!(h.state().flat_drag.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.input_mut().events.push(button(at + by, false));
    h.run_steps(2);
    assert_eq!(flat(&h).steps(), (0, 1), "nothing was changed");

    // the cells of a block, by a drag of the value
    h.state_mut()
        .call("block.select", serde_json::json!({"items": ["block:1"]}));
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "a block selected");
    let c = &start.blocks[0].corners;
    let label = format!("Cells from corner {} to {}", c[1], c[2]);
    let value = h
        .get_all_by_label(&label)
        .find(|n| n.accesskit_node().role() == Role::SpinButton)
        .unwrap()
        .rect()
        .center();
    drag(&mut h, value, egui::vec2(30.0, 0.0), 6);
    let now = flat(&h);
    assert_eq!(now.steps(), (1, 0), "one step for the drag");
    let (was, is) = (start.blocks[0].cells, now.blocks[0].cells);
    assert!(is[1] > was[1] && is[0] == was[0], "{was:?} {is:?}");
}

/// Invariant (2D blocks split and deleted in the window): a right click on
/// a block selects it and opens its menu; an entry under the pointer shows
/// its line and changes nothing, a click on it splits the block where the
/// right click was; Delete takes the selected block out, and Ctrl + Z
/// brings it back. Breaks if the menu opens for another block, the row's
/// entry cuts one block only, or the Delete key stays with the 3D
/// blocking; the engine test knows no menu.
#[test]
fn blocks_of_a_section_split_by_right_click() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/blocking/duct2d/blocks.json");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.open_path(path.clone());
            app
        });
    h.run_steps(3);
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let flat = |h: &Harness<'_, MurmelApp>| h.state().flat().unwrap().clone();
    let start = flat(&h);
    let r = h.state().viewport_rect;
    let middle = {
        let aspect = (r.width() / r.height()) as f64;
        let s = &h.state().session;
        let at = start.blocks[0].middle;
        let [x, y] = s.camera.projector([0.0; 3], 1.0, aspect)(at).unwrap();
        r.center() + egui::vec2(0.5 * x as f32 * r.width(), -0.5 * y as f32 * r.height())
    };
    let right_click = |h: &mut Harness<'_, MurmelApp>| {
        h.input_mut().events.push(egui::Event::PointerMoved(middle));
        h.run_steps(2);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: middle,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(2);
        }
        h.run_steps(3);
    };
    right_click(&mut h);
    assert_eq!(
        flat(&h).selection,
        [murmel_engine::flat::FlatPick::Block(1)]
    );
    assert_eq!(problems(&h), Vec::<String>::new(), "the menu");
    let entry = "Split block, upright line";
    h.get_by_label(entry).hover();
    h.run_steps(3);
    assert!(h.state().flat_split.is_some(), "its line is shown");
    assert_eq!(flat(&h).steps(), (0, 0), "nothing is split yet");
    h.get_by_label(entry).click();
    h.run_steps(5);
    let n = start.blocks.len();
    assert_eq!(flat(&h).blocks.len(), n + 1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(flat(&h).blocks.len(), n);

    // through the row: one block more for each it names
    right_click(&mut h);
    let label = |h: &Harness<'_, MurmelApp>| {
        h.query_all_by_label_contains("Split whole row")
            .filter_map(|n| n.accesskit_node().label())
            .find(|l| !l.contains("(1 block)"))
            .unwrap()
    };
    let label = label(&h);
    let more: usize = label
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    h.get_by_label(&label).click();
    h.run_steps(5);
    assert_eq!(flat(&h).blocks.len(), n + more, "{label}");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);

    h.state_mut()
        .call("block.select", serde_json::json!({"items": ["block:1"]}));
    h.run_steps(3);
    assert_eq!(problems(&h), Vec::<String>::new(), "the panel");
    h.key_press(egui::Key::Delete);
    h.run_steps(5);
    assert_eq!(flat(&h).blocks.len(), n - 1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(flat(&h).blocks, start.blocks);
}

/// Invariant (Blocking editor M3 "Build", the Final design's keys and
/// drags): New blocking opens the panel; X takes the Section tool and a
/// drag from the duct's wall sweeps its section into a block along the
/// duct, E takes the Extrude tool and a drag of the block's end face
/// grows a block on it, S takes the Split tool and a click on an edge
/// cuts its chain, Delete removes the selected block and Ctrl + Z brings
/// it back; each drag is one step and none moves the view; a click of
/// the Corners tool on a corner puts it in the next block's ring, which
/// Esc clears before it leaves the tool. Every control has a name.
/// Breaks if a build drag orbits the view or leaves several steps, a
/// tool key loses to MurmelCraft's own (X clips, S searches), or Esc
/// forgets the tool before the ring; the tool tests run the tools, not
/// the pointer and the keys.
#[test]
fn blocking_blocks_are_swept_extruded_split_and_deleted() {
    use murmel_engine::blocking::Tool;
    let dir = std::env::temp_dir().join(format!("murmel-window-m3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/blocking/tee/tee.stl");
    std::fs::copy(from, dir.join("tee.stl")).expect("copy");
    let (stl, topo) = (dir.join("tee.stl"), dir.join("topo.json"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(move |cc| {
            let mut app = MurmelApp::new(cc, None).unwrap();
            app.session.config_dir = None;
            app.bridge_path = None;
            app.call("mesh.open", serde_json::json!({"path": stl.clone()}));
            app.call("block.new", serde_json::json!({"path": topo.clone()}));
            app
        });
    h.run_steps(3);
    assert!(h.state().show_blocking, "New blocking opens the panel");
    h.state_mut()
        .call("view.standard", serde_json::json!({"view": "iso"}));
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let tool = |h: &Harness<'_, MurmelApp>| h.state().session.blocking.as_ref().map(|b| b.tool);
    let count = |h: &Harness<'_, MurmelApp>| {
        h.state().session.blocking.as_ref().map_or((0, 0), |b| {
            (b.file.blocks.len(), b.history.undo_steps().len())
        })
    };
    let r = h.state().viewport_rect;
    let screen = |h: &Harness<'_, MurmelApp>, p: [f64; 3]| {
        let s = &h.state().session;
        let (o, rad) = s
            .mesh
            .as_ref()
            .map(|m| (m.surface.origin, m.surface.radius))
            .expect("wall");
        let n = s
            .camera
            .project(o, rad, (r.width() / r.height()) as f64, p)
            .expect("in view");
        egui::pos2(
            r.left() + ((n[0] + 1.0) * 0.5) as f32 * r.width(),
            r.top() + ((1.0 - n[1]) * 0.5) as f32 * r.height(),
        )
    };
    let journal = h.state().session.journal.undo.len();
    let cam = h.state().session.camera.clone();
    // X: the Section tool; a drag along the duct sweeps a block
    h.key_press(egui::Key::X);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Section), "X, the editor's own");
    assert!(named(&h, "Section (X)"));
    let (a, z) = (
        screen(&h, [-0.6, -0.25, 0.0]),
        screen(&h, [-0.9, -0.25, 0.0]),
    );
    drag(&mut h, a, z - a, 8);
    assert_eq!(h.state().session.camera, cam, "the view did not move");
    assert_eq!(count(&h), (1, 1), "a sweep: one block, one step");
    // E: the Extrude tool; the end face at x = -0.6 grows inwards
    h.key_press(egui::Key::E);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Extrude), "E");
    let (a, z) = (screen(&h, [-0.6, 0.0, 0.0]), screen(&h, [-0.4, 0.0, 0.0]));
    drag(&mut h, a, z - a, 8);
    assert_eq!(count(&h), (2, 2), "extruded: one more block, one step");
    // S: the Split tool; a click on an edge along the first block
    h.key_press(egui::Key::S);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Split), "S, not search");
    let b = h.state().session.blocking.as_ref().expect("b");
    let v = &b.file.vertices;
    let edge = (0..v.len())
        .flat_map(|a| (0..v.len()).map(move |c| [a, c]))
        .find(|[a, c]| {
            let (p, q) = (v[*a], v[*c]);
            p[0] < q[0] - 0.1
                && q[0] < -0.55
                && p[1] > 0.2
                && p[2] > 0.2
                && (p[1] - q[1]).abs() < 1e-4
                && (p[2] - q[2]).abs() < 1e-4
        })
        .expect("the first block's top edge along the duct");
    let mid = [0, 1, 2].map(|k| (v[edge[0]][k] + v[edge[1]][k]) / 2.0);
    let at = screen(&h, mid);
    click(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(count(&h), (3, 3), "a click cuts the chain");
    // Delete the selected block; Ctrl + Z brings it back
    h.state_mut()
        .call("block.select", serde_json::json!({"items": ["block:0"]}));
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(count(&h), (2, 4), "Delete: the selected block");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(count(&h).0, 3, "Ctrl + Z");
    // Q: a click on a corner puts it in the ring; Esc clears it first
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    let corner = h
        .state()
        .session
        .blocking
        .as_ref()
        .expect("b")
        .file
        .vertices[edge[1]];
    let at = screen(&h, corner);
    click(&mut h, at, egui::Modifiers::NONE);
    let ring = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.ring.len())
    };
    assert_eq!(ring(&h), 1, "the corner is in the ring");
    assert!(shows(&h, "Next block: 1 of 8 corners"));
    assert_eq!(problems(&h), Vec::<String>::new(), "the ring's row");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(
        (ring(&h), tool(&h)),
        (0, Some(Tool::Corners)),
        "Esc: the ring"
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Select), "Esc again: Select");
    assert_eq!(
        h.state().session.journal.undo.len(),
        journal,
        "the view's journal is not walked"
    );
}

/// Invariant (Blocking editor M4 "Connect", the card of 14 December
/// 2026): while the Blocking panel is open B takes the Connect tool; with
/// the tee's junction removed a click on the left arm's end face picks it
/// (the panel names it, Esc forgets it before it leaves the tool), a
/// click on the branch's bottom face then fills the corner between them
/// in one step without moving the view, Ctrl + Z takes it back, and
/// Shift + click welds the first face onto the second instead (the two
/// corners off their shared edge go, one step, no block). Every control
/// has a name. Breaks if B loses to
/// MurmelCraft's own key, the second click orbits or picks instead of
/// connecting, Shift is not passed on (the corner would be filled), or
/// Esc forgets the tool before the face; the tool tests run the tools,
/// not the pointer and the keys.
#[test]
fn blocking_faces_are_connected_with_two_clicks() {
    use murmel_engine::blocking::Tool;
    let mut h = blocking_harness();
    h.state_mut()
        .call("block.remove_block", serde_json::json!({"blocks": [2]}));
    h.state_mut()
        .call("view.standard", serde_json::json!({"view": "iso"}));
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let tool = |h: &Harness<'_, MurmelApp>| h.state().session.blocking.as_ref().map(|b| b.tool);
    let count = |h: &Harness<'_, MurmelApp>| {
        h.state().session.blocking.as_ref().map_or((0, 0), |b| {
            (b.file.blocks.len(), b.history.undo_steps().len())
        })
    };
    let first = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .and_then(|b| b.first_face())
    };
    let r = h.state().viewport_rect;
    let screen = |h: &Harness<'_, MurmelApp>, p: [f64; 3]| {
        let s = &h.state().session;
        let (o, rad) = s
            .mesh
            .as_ref()
            .map(|m| (m.surface.origin, m.surface.radius))
            .expect("wall");
        let n = s
            .camera
            .project(o, rad, (r.width() / r.height()) as f64, p)
            .expect("in view");
        egui::pos2(
            r.left() + ((n[0] + 1.0) * 0.5) as f32 * r.width(),
            r.top() + ((1.0 - n[1]) * 0.5) as f32 * r.height(),
        )
    };
    let journal = h.state().session.journal.undo.len();
    let cam = h.state().session.camera.clone();
    let (blocks, steps) = count(&h);
    assert_eq!(blocks, 4);
    // B: the Connect tool; a click picks the left arm's end face
    h.key_press(egui::Key::B);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Connect), "B, the editor's own");
    assert!(named(&h, "Connect (B)"));
    assert!(shows(&h, "Click an outside face to start."));
    let left = screen(&h, [-0.25, 0.1, 0.0]);
    let bottom = screen(&h, [-0.15, 0.25, -0.05]);
    click(&mut h, left, egui::Modifiers::NONE);
    let f = first(&h).expect("the first face");
    let key = murmel_engine::blocking::face_key;
    assert_eq!(key(f), key([1, 3, 5, 7]));
    assert!(shows(
        &h,
        &format!("First face: {}-{}-{}-{}", f[0], f[1], f[2], f[3])
    ));
    assert_eq!(problems(&h), Vec::<String>::new(), "the first face's row");
    // Esc forgets the face, not the tool
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(
        (first(&h), tool(&h)),
        (None, Some(Tool::Connect)),
        "Esc: the face"
    );
    // pick it again, then the branch's bottom: the corner is filled
    click(&mut h, left, egui::Modifiers::NONE);
    assert!(first(&h).is_some());
    click(&mut h, bottom, egui::Modifiers::NONE);
    assert_eq!(h.state().session.camera, cam, "the view did not move");
    assert_eq!(
        count(&h),
        (5, steps + 1),
        "the corner filled: one block, one step"
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(count(&h).0, 4, "Ctrl + Z");
    // Shift + click welds the first face onto the second: the two corners
    // off the edge they share go, in one step
    h.state_mut()
        .call("block.select", serde_json::json!({"clear": true}));
    h.run_steps(2);
    click(&mut h, left, egui::Modifiers::NONE);
    assert!(first(&h).is_some());
    let corners = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.file.vertices.len())
    };
    assert_eq!(corners(&h), 24);
    click_holding(&mut h, bottom, egui::Modifiers::SHIFT);
    assert_eq!(corners(&h), 22, "Shift: a weld, not a corner fill");
    assert_eq!(count(&h), (4, steps + 1), "no block, one step");
    assert_eq!(first(&h), None, "the corners are numbered anew");
    assert_eq!(h.state().notice.as_deref(), Some("Welded: 2 corners went."));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(corners(&h), 24, "Ctrl + Z");
    assert!(first(&h).is_some(), "the undo brings the first face back");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Connect), "Esc: the face first");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Select), "Esc again: Select");
    assert_eq!(
        h.state().session.journal.undo.len(),
        journal,
        "the view's journal is not walked"
    );
}

/// Invariant (Blocking editor M2 "Corners", the editor's keys decided
/// 2026-12-14): while the Blocking panel is open, Q takes the Corners
/// tool and a click on the wall places a corner there; V takes the Move
/// tool and a drag of that corner onto another corner welds it, the drag
/// and the weld one step; Ctrl + Z steps the blocking back (not the
/// view), and Esc goes back to Select. With the panel closed Q does
/// nothing. Every control has a name. Breaks if the editor's keys lose
/// to MurmelCraft's own, the click picks instead of placing, the drag
/// orbits the view, the weld at the drop becomes a step of its own, or
/// Ctrl + Z walks the view's journal; the tool tests run the tools, not
/// the pointer and the keys. A corner clicked on the wall is tied to it,
/// with Alt it is free.
#[test]
fn blocking_corners_are_placed_dragged_welded_and_undone() {
    use murmel_engine::blocking::{SnapMode, Target, Tool};
    let mut h = blocking_harness();
    h.state_mut()
        .call("view.standard", serde_json::json!({"view": "front"}));
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let tool = |h: &Harness<'_, MurmelApp>| h.state().session.blocking.as_ref().map(|b| b.tool);
    let corners = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.file.vertices.len())
    };
    let steps = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.history.undo_steps().len())
    };
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Corners), "Q");
    assert!(named(&h, "Corners (Q)"));
    assert_eq!(problems(&h), Vec::<String>::new(), "the Corners tool");
    let r = h.state().viewport_rect;
    let screen = |n: [f64; 2]| {
        egui::pos2(
            r.left() + ((n[0] + 1.0) * 0.5) as f32 * r.width(),
            r.top() + ((1.0 - n[1]) * 0.5) as f32 * r.height(),
        )
    };
    // a place on the wall away from every corner
    let mut on_wall = None;
    'scan: for i in -6..=6 {
        for j in -6..=6 {
            let n = [i as f64 / 10.0, j as f64 / 10.0];
            if let Some(Target::Wall { .. }) =
                h.state().session.block_target(n, None, SnapMode::All)
            {
                on_wall = Some(n);
                break 'scan;
            }
        }
    }
    let n = on_wall.expect("the wall shows");
    let journal = h.state().session.journal.undo.len();
    let before = corners(&h);
    click(&mut h, screen(n), egui::Modifiers::NONE);
    assert_eq!(corners(&h), before + 1, "a click places a corner");
    assert_eq!(steps(&h), 1);
    let new = before;
    let tied = |h: &Harness<'_, MurmelApp>, v: usize| {
        h.state()
            .session
            .blocking
            .as_ref()
            .is_some_and(|b| b.file.ties.contains_key(&v))
    };
    assert!(tied(&h, new), "snapped on the wall: tied to it");
    h.key_press(egui::Key::V);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Move), "V, the editor's own");
    // drag the new corner onto corner 0
    let s = &h.state().session;
    let (o, rad) = s
        .mesh
        .as_ref()
        .map(|m| (m.surface.origin, m.surface.radius))
        .expect("wall");
    let aspect = (r.width() / r.height()) as f64;
    let b = s.blocking.as_ref().expect("blocking");
    let from = s
        .camera
        .project(o, rad, aspect, b.file.vertices[new])
        .expect("in view");
    let onto = s
        .camera
        .project(o, rad, aspect, b.file.vertices[0])
        .expect("in view");
    let cam = s.camera.clone();
    let (a, z) = (screen(from), screen(onto));
    drag(&mut h, a, z - a, 8);
    assert_eq!(h.state().session.camera, cam, "the view did not move");
    assert_eq!(corners(&h), before, "dropped on a corner: welded");
    assert_eq!(steps(&h), 2, "the drag and the weld are one step");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(
        corners(&h),
        before + 1,
        "Ctrl + Z: the drag and weld undone"
    );
    assert_eq!(steps(&h), 1);
    assert_eq!(
        h.state().session.journal.undo.len(),
        journal,
        "the view's journal is not walked"
    );
    // Alt + click: no snap, a free corner where the pointer meets the wall
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    let r2 = h.state().viewport_rect;
    assert_eq!(r2, r, "the view kept its place");
    // pressed and let go one frame apart (a frame is a quarter second
    // here; held longer it is no click)
    let alt = egui::Modifiers::ALT;
    let button = |pressed| egui::Event::PointerButton {
        pos: screen(n),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: alt,
    };
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(alt));
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(screen(n)));
    h.run_steps(1);
    h.input_mut().events.push(button(true));
    h.run_steps(1);
    h.input_mut().events.push(button(false));
    h.run_steps(1);
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(corners(&h), before + 2, "Alt + click places a corner");
    assert!(!tied(&h, before + 1), "Alt: free");
    // M3: the clicked corners are the next block's ring; Esc clears it
    // first, then goes back to Select
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Corners), "Esc: the ring first");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Select), "Esc");
    h.state_mut().show_blocking = false;
    h.run_steps(2);
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    assert_eq!(
        tool(&h),
        Some(Tool::Select),
        "no editor keys without the panel"
    );
}

/// Where a point of the model lies in the window's view.
fn view_point(h: &Harness<'_, MurmelApp>, p: [f64; 3]) -> egui::Pos2 {
    let r = h.state().viewport_rect;
    let s = &h.state().session;
    let (o, rad) = s
        .mesh
        .as_ref()
        .map(|m| (m.surface.origin, m.surface.radius))
        .expect("a wall");
    let n = s
        .camera
        .project(o, rad, (r.width() / r.height()) as f64, p)
        .expect("in view");
    egui::pos2(
        r.left() + ((n[0] + 1.0) * 0.5) as f32 * r.width(),
        r.top() + ((1.0 - n[1]) * 0.5) as f32 * r.height(),
    )
}

/// The tutorial docs/blocking-tutorial.md, walked step by step as it is
/// written, with the keys and clicks a Mac user makes (Cmd is
/// `Modifiers::COMMAND`, the delete key is Backspace). With
/// `MURMEL_TUTORIAL_OUT` set (the ignored picture test) the window is
/// drawn with wgpu, its pictures are written there and so is the blocking
/// built from scratch, for `kofl mesh` (tools/checks/blocking-tutorial.sh).
fn blocking_tutorial(out: Option<std::path::PathBuf>) {
    use murmel_engine::blocking::{SnapMode, Target, Tool};
    let dir = std::env::temp_dir().join(format!(
        "murmel-tutorial-{}-{}",
        std::process::id(),
        out.is_some()
    ));
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/blocking/tee");
    for sub in ["tee", "new"] {
        std::fs::create_dir_all(dir.join(sub)).expect("folder");
        std::fs::copy(fixture.join("tee.stl"), dir.join(sub).join("tee.stl")).expect("copy");
    }
    std::fs::copy(fixture.join("topo.json"), dir.join("tee/topo.json")).expect("copy");
    let new = |cc: &mut eframe::CreationContext<'_>| {
        let mut app = MurmelApp::new(cc, None).unwrap();
        app.session.config_dir = None;
        app.bridge_path = None;
        app.session.spacemouse = Default::default();
        app
    };
    let b = Harness::builder()
        // tall enough for the whole Prepare menu
        .with_size(egui::vec2(1440.0, 1020.0))
        .with_pixels_per_point(1.0);
    let mut h = if out.is_some() {
        b.with_render_cursor(false).wgpu().build_eframe(new)
    } else {
        b.build_eframe(new)
    };
    h.run_steps(3);
    // `settle` frames first; none right after a hover, so the wall's own
    // tip (it comes after 0.4 s at rest) does not cover the preview
    let shot_after = |h: &mut Harness<'_, MurmelApp>, name: &str, settle: usize| {
        if let Some(out) = &out {
            h.run_steps(settle);
            let path = out.join(format!("{name}.png"));
            h.render().expect("drawn").save(&path).expect("saved");
            eprintln!("wrote {}", path.display());
        }
    };
    let shot = |h: &mut Harness<'_, MurmelApp>, name: &str| shot_after(h, name, 4);
    let shot_now = |h: &mut Harness<'_, MurmelApp>, name: &str| shot_after(h, name, 0);
    let tool = |h: &Harness<'_, MurmelApp>| h.state().session.blocking.as_ref().map(|b| b.tool);
    let blocks = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.file.blocks.len())
    };
    let corners = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.file.vertices.len())
    };
    let hover = |h: &mut Harness<'_, MurmelApp>, at: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(1);
    };
    let cmd = egui::Modifiers::COMMAND;
    let iso = |h: &mut Harness<'_, MurmelApp>| {
        h.state_mut()
            .call("view.standard", serde_json::json!({"view": "iso"}));
        h.state_mut().call("view.fit", serde_json::json!({}));
        h.run_steps(3);
    };

    // Lesson 1: Prepare lists the five blocking entries; Open blocking…
    // (its file dialog picks tee/topo.json) opens the tee.
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Prepare"))
        .click();
    h.run_steps(3);
    for entry in [
        "New blocking…",
        "Open blocking…",
        "Blocking panel",
        "Save blocking",
        "Close blocking",
    ] {
        assert!(
            h.query_by(
                |n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with(entry))
            )
            .is_some(),
            "Prepare ▸ {entry}"
        );
    }
    shot(&mut h, "01-prepare-menu");
    // the menu closes with a second click on its name
    h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Prepare"))
        .click();
    h.run_steps(3);
    assert!(
        h.query_by(|n| n.role() == Role::Button
            && n.label().is_some_and(|l| l.starts_with("Open blocking…")))
            .is_none(),
        "the menu closed"
    );
    h.state_mut().call(
        "block.open",
        serde_json::json!({"path": dir.join("tee/topo.json")}),
    );
    h.run_steps(3);
    assert!(h.state().show_blocking, "the panel opens");
    assert!(shows(&h, "topo.json · 5 blocks · 24 corners"));
    assert!(named_from(&h, "Passed: "));
    iso(&mut h);
    shot(&mut h, "02-the-tee-opened");
    // Pick ▸ Blocks, a click in the middle picks a block
    // the filter row's Blocks, not the Blocks list's heading
    let filter = |n: &AccessKitNode<'_>| {
        n.label().as_deref() == Some("Blocks") && !matches!(n.role(), Role::Label | Role::Heading)
    };
    h.get_by(filter).scroll_to_me();
    h.run_steps(2);
    h.get_by(filter).click();
    h.run_steps(2);
    assert_eq!(
        h.state().session.blocking.as_ref().map(|b| b.filter),
        Some(murmel_engine::blocking::Filter::Blocks),
        "Pick: Blocks"
    );
    let mid = view_point(&h, [0.0, 0.0, 0.0]);
    click(&mut h, mid, egui::Modifiers::NONE);
    let picked = h
        .state()
        .session
        .blocking
        .as_ref()
        .map(|b| b.selection.clone())
        .unwrap_or_default();
    assert!(
        matches!(picked.as_slice(), [murmel_engine::blocking::Pick::Block(_)]),
        "{picked:?}"
    );
    shot(&mut h, "03-a-block-picked");
    h.get_by_role_and_label(Role::Button, "Close blocking")
        .click();
    h.run_steps(3);
    assert!(h.state().session.blocking.is_none());

    // Lesson 2: File ▸ Import ▸ STL surface… tee.stl, Prepare ▸ New
    // blocking… new/topo.json; Q, a click on the wall places a tied
    // corner, Option + click a free one, V drags one onto the other and
    // welds it, Cmd + Z twice takes the weld and the free corner back.
    h.state_mut().call(
        "mesh.open",
        serde_json::json!({"path": dir.join("new/tee.stl")}),
    );
    h.run_steps(3);
    h.state_mut().call(
        "block.new",
        serde_json::json!({"path": dir.join("new/topo.json")}),
    );
    h.run_steps(3);
    assert!(h.state().show_blocking, "New blocking opens the panel");
    iso(&mut h);
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Corners), "Q");
    let r = h.state().viewport_rect;
    let at_ndc = |n: [f64; 2]| {
        egui::pos2(
            r.left() + ((n[0] + 1.0) * 0.5) as f32 * r.width(),
            r.top() + ((1.0 - n[1]) * 0.5) as f32 * r.height(),
        )
    };
    let mut walls = Vec::new();
    for i in -8..=8 {
        for j in -8..=8 {
            let n = [i as f64 / 20.0, j as f64 / 20.0];
            if let Some(Target::Wall { .. }) =
                h.state().session.block_target(n, None, SnapMode::All)
            {
                walls.push(n);
            }
        }
    }
    assert!(walls.len() > 4, "the wall shows");
    let (a, z) = (walls[0], walls[walls.len() / 2]);
    hover(&mut h, at_ndc(a));
    shot_now(&mut h, "04-the-corner-marker");
    click(&mut h, at_ndc(a), egui::Modifiers::NONE);
    assert_eq!(corners(&h), 1, "a click places a corner");
    let tied = |h: &Harness<'_, MurmelApp>, v: usize| {
        h.state()
            .session
            .blocking
            .as_ref()
            .is_some_and(|b| b.file.ties.contains_key(&v))
    };
    assert!(tied(&h, 0), "on the wall: tied");
    click_holding(&mut h, at_ndc(z), egui::Modifiers::ALT);
    assert_eq!(corners(&h), 2, "Option + click places a corner");
    assert!(!tied(&h, 1), "Option: free");
    h.key_press(egui::Key::V);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Move), "V");
    let vs = h
        .state()
        .session
        .blocking
        .as_ref()
        .expect("b")
        .file
        .vertices
        .clone();
    let (from, onto) = (view_point(&h, vs[1]), view_point(&h, vs[0]));
    drag(&mut h, from, onto - from, 8);
    assert_eq!(corners(&h), 1, "dropped on a corner: welded");
    for _ in 0..2 {
        h.key_press_modifiers(cmd, egui::Key::Z);
        h.run_steps(2);
    }
    assert_eq!(corners(&h), 1, "Cmd + Z twice: one corner left");
    h.key_press_modifiers(cmd, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(corners(&h), 0, "and once more: none");

    // Lesson 3: the tee from scratch. X sweeps a section of the left arm
    // to its open end; E grows its inner face to the junction, where the
    // sweep stops; the same on the right arm (its inner face is seen from
    // View ▸ Standard views ▸ Back left top); Q and eight clicks on the
    // two inner faces' corners build the junction; E grows its back face
    // up the branch; S cuts a chain; delete and Cmd + Z.
    let x_span = |h: &Harness<'_, MurmelApp>, k: usize, axis: usize| {
        let b = h.state().session.blocking.as_ref().expect("b");
        let xs: Vec<f64> = b.file.blocks[k]
            .vertices
            .iter()
            .map(|i| b.file.vertices[*i][axis])
            .collect();
        (
            xs.iter().copied().fold(f64::MAX, f64::min),
            xs.iter().copied().fold(f64::MIN, f64::max),
        )
    };
    h.key_press(egui::Key::X);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Section), "X");
    let (a, z) = (
        view_point(&h, [-0.6, -0.25, 0.0]),
        view_point(&h, [-1.0, -0.25, 0.0]),
    );
    hover(&mut h, a);
    shot_now(&mut h, "05-the-section-under-the-pointer");
    drag(&mut h, a, z - a, 10);
    assert_eq!(blocks(&h), 1, "the left arm's end swept");
    let (lo, hi) = x_span(&h, 0, 0);
    assert!(
        (lo + 1.0).abs() < 0.05 && (hi + 0.6).abs() < 0.01,
        "{lo} {hi}"
    );
    h.key_press(egui::Key::E);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Extrude), "E");
    let (a, z) = (
        view_point(&h, [-0.6, 0.0, 0.0]),
        view_point(&h, [0.1, 0.0, 0.0]),
    );
    drag(&mut h, a, z - a, 10);
    assert_eq!(blocks(&h), 2, "grown to the junction");
    let (lo, hi) = x_span(&h, 1, 0);
    assert!(
        (lo + 0.6).abs() < 0.01 && (hi + 0.25).abs() < 0.02,
        "stopped at the junction: {lo} {hi}"
    );
    shot(&mut h, "06-the-left-arm-grown-to-the-junction");
    // the junction: E with Option moves the left arm's inner face straight
    // across to the far side of the branch; then E sweeps the junction's
    // right face along the right arm to its open end
    let drag_holding =
        |h: &mut Harness<'_, MurmelApp>, a: egui::Pos2, z: egui::Pos2, mods: egui::Modifiers| {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: mods,
            };
            h.input_mut()
                .events
                .push(egui::Event::ModifiersChanged(mods));
            h.input_mut().events.push(egui::Event::PointerMoved(a));
            h.run_steps(2);
            h.input_mut().events.push(button(a, true));
            h.run_steps(1);
            for i in 1..=10 {
                let p = a + (z - a) * (i as f32 / 10.0);
                h.input_mut().events.push(egui::Event::PointerMoved(p));
                h.run_steps(1);
            }
            h.input_mut().events.push(button(z, false));
            h.run_steps(1);
            h.input_mut()
                .events
                .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            h.run_steps(2);
        };
    let (_, inner) = x_span(&h, 1, 0);
    let (a, z) = (
        view_point(&h, [inner, 0.0, 0.0]),
        view_point(&h, [0.25, 0.0, 0.0]),
    );
    drag_holding(&mut h, a, z, egui::Modifiers::ALT);
    assert_eq!(blocks(&h), 3, "the junction, straight");
    let (lo, hi) = x_span(&h, 2, 0);
    assert!(
        (lo - inner).abs() < 0.01 && (hi - 0.25).abs() < 0.03,
        "across the branch: {lo} {hi}"
    );
    let (a, z) = (
        view_point(&h, [hi, 0.0, 0.0]),
        view_point(&h, [1.0, 0.0, 0.0]),
    );
    drag(&mut h, a, z - a, 10);
    assert_eq!(blocks(&h), 4, "the right arm swept");
    let (lo2, hi2) = x_span(&h, 3, 0);
    assert!(
        (lo2 - hi).abs() < 0.01 && (hi2 - 1.0).abs() < 0.05,
        "to the open end: {lo2} {hi2}"
    );
    shot(&mut h, "07-the-junction-and-the-right-arm");
    let (lo, hi) = x_span(&h, 2, 0);
    assert!(
        (lo + 0.25).abs() < 0.03 && (hi - 0.25).abs() < 0.03,
        "{lo} {hi}"
    );
    // E on the junction's back face, which looks at Back left top
    h.state_mut().call(
        "view.standard",
        serde_json::json!({"view": "back_left_top"}),
    );
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    h.key_press(egui::Key::E);
    h.run_steps(2);
    let (a, z) = (
        view_point(&h, [0.0, 0.25, 0.0]),
        view_point(&h, [0.0, 1.25, 0.0]),
    );
    drag(&mut h, a, z - a, 10);
    assert_eq!(blocks(&h), 5, "the branch extruded");
    let (lo, hi) = x_span(&h, 4, 1);
    assert!(
        (lo - 0.25).abs() < 0.01 && (hi - 1.25).abs() < 0.05,
        "up the branch to its open end: {lo} {hi}"
    );
    shot(&mut h, "08-the-branch-extruded");
    iso(&mut h);
    h.key_press(egui::Key::S);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Split), "S");
    // the top front edge of the left arm's end block
    let mid = {
        let (lo, hi) = x_span(&h, 0, 0);
        [(lo + hi) / 2.0, -0.25, 0.25]
    };
    let at = view_point(&h, mid);
    hover(&mut h, at);
    shot_now(&mut h, "09-a-cut-shown-before-the-click");
    click(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(blocks(&h), 6, "the left arm's end cut in two");
    // delete a block with the Mac's delete key, Cmd + Z brings it back
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(tool(&h), Some(Tool::Select));
    h.state_mut()
        .call("block.select", serde_json::json!({"items": ["block:4"]}));
    assert!(
        (x_span(&h, 4, 1).1 - 1.25).abs() < 0.05,
        "block 4 is the branch's"
    );
    h.run_steps(2);
    h.key_press(egui::Key::Backspace);
    h.run_steps(2);
    assert_eq!(blocks(&h), 5, "Backspace (the Mac's delete key) deletes it");
    h.key_press_modifiers(cmd, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(blocks(&h), 6, "Cmd + Z brings it back");
    // Cells along the chain: an edge selected, + adds one
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    let edge = {
        let b = h.state().session.blocking.as_ref().expect("b");
        let v = &b.file.blocks[0].vertices;
        v.iter()
            .flat_map(|a| v.iter().map(move |c| [*a, *c]))
            .find(|e| e[0] < e[1] && b.chain_cells(*e).is_some())
            .expect("an edge of the first block")
    };
    h.state_mut().call(
        "block.select",
        serde_json::json!({"items": [format!("edge:{}-{}", edge[0], edge[1])]}),
    );
    h.run_steps(2);
    let cells = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .and_then(|b| b.chain_cells([edge[0], edge[1]]))
    };
    let before = cells(&h).expect("a chain");
    h.get_by_role_and_label(Role::Button, "More cells")
        .scroll_to_me();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "More cells").click();
    h.run_steps(2);
    assert_eq!(cells(&h), Some(before + 1), "+ adds a cell");
    iso(&mut h);
    shot(&mut h, "10-the-tee-built-by-hand");
    assert!(named_from(&h, "Passed: "), "the check passes");
    h.key_press_modifiers(cmd, egui::Key::S);
    h.run_steps(2);
    let saved = std::fs::read_to_string(dir.join("new/topo.json")).expect("saved");
    assert!(saved.contains("koflcraft.block-topology"));
    assert!(
        !h.state().session.blocking.as_ref().expect("b").unsaved,
        "Cmd + S saved it"
    );
    if let Some(out) = &out {
        std::fs::copy(dir.join("new/topo.json"), out.join("tee-by-hand.json")).expect("copy");
    }

    let action = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .and_then(|b| b.preview.clone())
            .map(|p| serde_json::to_value(p).expect("json")["action"].clone())
    };
    // Lesson 4: the fixture again; Block 2 deleted from the list; B, the
    // left arm's end face twice fills the closed gap; then the corner
    // fill and the weld (Shift + click), each taken back with Cmd + Z.
    h.state_mut().call(
        "block.open",
        serde_json::json!({"path": dir.join("tee/topo.json")}),
    );
    h.run_steps(3);
    iso(&mut h);
    assert_eq!(blocks(&h), 5);
    h.get_by_label("Block 2: 6 × 6 × 6 cells").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Block 2: 6 × 6 × 6 cells").click();
    h.run_steps(3);
    h.key_press(egui::Key::Backspace);
    h.run_steps(2);
    assert_eq!(blocks(&h), 4, "the junction deleted");
    h.key_press(egui::Key::B);
    h.run_steps(2);
    let left = view_point(&h, [-0.25, 0.1, 0.0]);
    let bottom = view_point(&h, [-0.15, 0.25, -0.05]);
    click(&mut h, left, egui::Modifiers::NONE);
    let first = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .and_then(|b| b.first_face())
    };
    assert!(first(&h).is_some(), "the first face");
    assert!(named_from(&h, "First face: "));
    assert!(
        !shows(
            &h,
            "A closed gap lies behind it: click it again to fill it."
        ),
        "the tee's gap is open at its front and bottom: no closed gap"
    );
    shot(&mut h, "11-the-first-face-picked");
    h.state_mut()
        .call("block.select", serde_json::json!({"clear": true}));
    h.run_steps(2);
    click(&mut h, left, egui::Modifiers::NONE);
    hover(&mut h, bottom);
    assert_eq!(action(&h), Some(serde_json::json!("corner")));
    shot_now(&mut h, "12-a-corner-fill-shown-before-the-click");
    click(&mut h, bottom, egui::Modifiers::NONE);
    assert_eq!(blocks(&h), 5, "the corner filled");
    h.key_press_modifiers(cmd, egui::Key::Z);
    h.run_steps(2);
    h.state_mut()
        .call("block.select", serde_json::json!({"clear": true}));
    h.run_steps(2);
    click(&mut h, left, egui::Modifiers::NONE);
    click_holding(&mut h, bottom, egui::Modifiers::SHIFT);
    assert_eq!(corners(&h), 22, "Shift + click: welded");
    assert_eq!(h.state().notice.as_deref(), Some("Welded: 2 corners went."));
    shot(&mut h, "13-the-face-welded");
    h.key_press_modifiers(cmd, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(corners(&h), 24, "Cmd + Z");
    // a bridge across the gap to the right arm's end face, which looks
    // away from the Home view: View ▸ Standard views ▸ Front left top
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    click(&mut h, left, egui::Modifiers::NONE);
    assert!(first(&h).is_some());
    h.state_mut().call(
        "view.standard",
        serde_json::json!({"view": "front_left_top"}),
    );
    h.state_mut().call("view.fit", serde_json::json!({}));
    h.run_steps(3);
    let right = view_point(&h, [0.25, 0.1, 0.0]);
    hover(&mut h, right);
    assert_eq!(action(&h), Some(serde_json::json!("bridge")));
    shot_now(&mut h, "14-a-bridge-shown-before-the-click");
    click(&mut h, right, egui::Modifiers::NONE);
    assert_eq!(blocks(&h), 5, "the junction bridged again");
    assert_eq!(corners(&h), 24, "on the corners that were there");
    h.key_press_modifiers(cmd, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(blocks(&h), 4);
    // Q and eight clicks: the corners of the two end faces at the gap
    // (a click within 8 pixels of a corner picks it, wherever it lies). In
    // the Home view two of them lie one behind the other, so the view is
    // turned a little first (Cmd + drag)
    iso(&mut h);
    h.state_mut().call(
        "view.orbit",
        serde_json::json!({"yaw_deg": 20.0, "pitch_deg": 0.0}),
    );
    h.run_steps(3);
    h.key_press(egui::Key::Q);
    h.run_steps(2);
    let ring = |h: &Harness<'_, MurmelApp>| {
        h.state()
            .session
            .blocking
            .as_ref()
            .map_or(0, |b| b.ring.len())
    };
    let gap: Vec<[f64; 3]> = {
        let b = h.state().session.blocking.as_ref().expect("b");
        let mut f: Vec<[f64; 3]> = b
            .file
            .vertices
            .iter()
            .copied()
            .filter(|p| (p[0].abs() - 0.25).abs() < 0.01 && p[1] < 0.3)
            .collect();
        f.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        f
    };
    assert_eq!(gap.len(), 8, "the two end faces' corners: {gap:?}");
    for (n, p) in gap.iter().enumerate() {
        let at = view_point(&h, *p);
        click(&mut h, at, egui::Modifiers::NONE);
        if n == 3 {
            assert_eq!(ring(&h), 4, "four corners picked");
            assert!(shows(&h, "Next block: 4 of 8 corners"));
            shot(&mut h, "15-four-corners-picked");
        }
    }
    assert_eq!(blocks(&h), 5, "the eighth click built the junction");
    assert_eq!(ring(&h), 0, "the ring is cleared");
    assert_eq!(corners(&h), 24, "of the corners that were there");
    assert!(named_from(&h, "Passed: "), "the tee passes its check again");
    assert_eq!(problems(&h), Vec::<String>::new(), "every control named");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant (the maintainer's ask of 15 December 2026 for a tutorial
/// whose every step is checked): docs/blocking-tutorial.md works as
/// written. Breaks if a menu entry, key, tool, fixture or message it
/// names changes; change the tutorial with it.
#[test]
fn blocking_tutorial_works_as_written() {
    blocking_tutorial(None);
}

/// The tutorial's pictures (not a check of its own):
/// `MURMEL_TUTORIAL_OUT=DIR cargo test -p murmel-app --bin murmelcraft
/// blocking_tutorial_pictures -- --ignored`.
#[test]
#[ignore = "tutorial pictures: needs MURMEL_TUTORIAL_OUT and a GPU or lavapipe"]
fn blocking_tutorial_pictures() {
    let out = std::path::PathBuf::from(
        std::env::var("MURMEL_TUTORIAL_OUT").expect("MURMEL_TUTORIAL_OUT"),
    );
    std::fs::create_dir_all(&out).expect("folder");
    blocking_tutorial(Some(out));
}

/// Invariant (the maintainer's cards of 2026-12-30, "all switchable by
/// the user"): the right-click menu of the open mesh turns its inside
/// colour on, a patch then has Inside colour… and Swap, the colour
/// window edits the inside alone, and Settings has the same switches and
/// both colours, all with names. Breaks if a menu entry calls another
/// tool or the colour window sets the outside; the tools' test does not
/// click.
#[test]
fn the_inside_colour_is_set_from_the_tree() {
    let mut h = harness();
    h.state_mut().call("display.sides", json!({"volume": true}));
    h.run_steps(2);
    h.get_by_label("outlet, 85 faces").click_secondary();
    h.run_steps(3);
    h.get_by_label("Swap inside and outside").click();
    h.run_steps(3);
    let m = h.state().session.mesh.as_ref().unwrap();
    let outlet = murmel_engine::Item::parse("patch:outlet", &m.mesh).unwrap();
    assert!(h.state().session.display.sides.swapped.contains(&outlet));
    h.get_by_label("outlet, 85 faces").click_secondary();
    h.run_steps(3);
    h.get_by_label("Inside colour…").click();
    h.run_steps(3);
    assert!(named(&h, "Inside colour of outlet"));
    let field = |h: &egui_kittest::Harness<'_, _>| {
        h.get_by_role_and_label(Role::TextInput, "Hex code").click();
    };
    field(&h);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Hex code")
        .type_text("12AB34");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let d = &h.state().session.display;
    assert_eq!(
        d.sides.inside.get(&outlet).map(|c| c.hex()),
        Some("#12AB34".to_string())
    );
    assert!(d.colors.is_empty(), "the outside is left alone");
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
}

/// Invariant (the maintainer's card of 2026-12-30, "Own row in the
/// tree"): the volume mesh's surface has a row whose eye shows it in the
/// mesh's place, whose menu sets its lines, and Shift+T goes back to the
/// mesh; every control has a name. The tools' test clicks nothing.
#[test]
fn the_mesh_surface_has_a_row_of_its_own() {
    let mut h = harness();
    h.get_by_label("Show Mesh surface").click();
    h.run_steps(3);
    let d = &h.state().session.display;
    assert!(d.mesh_surface_on() && !d.geometry.shown);
    h.get_by_role_and_label(Role::Button, "Mesh surface")
        .click_secondary();
    h.run_steps(3);
    h.get_by_label("Outer shell only").click();
    h.run_steps(3);
    assert!(h.state().session.display.mesh_surface.outer_only);
    let issues = problems(&h);
    assert!(issues.is_empty(), "{issues:#?}");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::T);
    h.run_steps(3);
    let d = &h.state().session.display;
    assert!(d.geometry.shown && !d.mesh_surface_on());
}

/// Invariant (the maintainer's ask of 2027-01-01): the colour bar's menu
/// shows a temperature's range in °C, switches the unit (Min and Max
/// follow, the range drawn stays), and keeps the new unit as the default
/// in settings.toml; Settings ▸ Units then shows it and changes it. A Min
/// typed in the shown unit reaches the tool in the file's. Breaks when
/// the menu prints or stores the wrong side of the conversion; the tool
/// tests check the tools, not the numbers typed.
#[test]
fn units_switch_on_the_colour_bar_and_in_settings() {
    let dir = std::env::temp_dir().join(format!("murmel-app-units-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = harness();
    h.state_mut().session.config_dir = Some(dir.clone());
    h.state_mut().session.settings_version = Some(murmel_engine::settings::VERSION.into());
    let result = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-fixtures/vtkhdf/shock_fields.vtkhdf");
    h.state_mut().open_path(result);
    h.state_mut().call(
        "display.color_by",
        serde_json::json!({"by": "field", "field": "temperature"}),
    );
    h.run_steps(3);
    let low = |h: &Harness<'_, MurmelApp>| {
        h.get_by_role_and_label(Role::SpinButton, "Min")
            .accesskit_node()
            .numeric_value()
            .unwrap()
    };
    h.get_by_label("Field settings: temperature").click();
    h.run_steps(3);
    let celsius = low(&h);
    h.get_by_label("Unit: K").click();
    h.run_steps(3);
    let kelvin = low(&h);
    assert!(
        (kelvin - celsius - 273.15).abs() < 0.02,
        "{kelvin} {celsius}"
    );
    assert!(h.state().session.units.defaults.is_empty(), "for now only");
    h.get_by_label("Keep K as my default").click();
    h.run_steps(3);
    let (st, _, _) = murmel_engine::settings::load(&dir, false);
    assert_eq!(st.units.values().collect::<Vec<_>>(), ["K"]);
    assert!(!named(&h, "Keep K as my default"), "it is the default now");
    assert_eq!(problems(&h), Vec::<String>::new(), "the menu");

    // A bound set in °C is stored in kelvin.
    h.get_by_label("Unit: °C").click();
    h.run_steps(3);
    let min = h.get_by_role_and_label(Role::SpinButton, "Min");
    min.click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::SpinButton, "Min")
        .type_text("-10");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    match h.state().session.field_style().range {
        murmel_engine::RangeMode::Fixed { min, .. } => {
            assert!((min - 263.15).abs() < 1e-9, "{min}");
        }
        ref other => panic!("{other:?}"),
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    h.state_mut().settings_open = true;
    h.run_steps(3);
    h.get_by_label("Temperature: K").click();
    h.run_steps(3);
    h.get_by_label("°F").click();
    h.run_steps(3);
    assert!(named(&h, "Temperature: °F"));
    assert!(h.state().session.units.now.is_empty(), "it shows at once");
    // The other quantities open below the usual three.
    assert!(!named(&h, "Density: As in the file"));
    h.get_by_label("Other quantities").click();
    h.run_steps(8);
    assert!(named(&h, "Density: As in the file"));
    h.get_by_label("Reset to the built-in units").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Reset to the built-in units").click();
    h.run_steps(3);
    assert!(named(&h, "Temperature: °C"));
    assert_eq!(problems(&h), Vec::<String>::new(), "Settings");
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant (the maintainer's card of 2027-01-01): settings of another
/// version bring one question, before anything else opens over the
/// window; Keep leaves them, the built-in settings replace them, and it
/// is gone after either. Breaks when the question is not drawn, lets the
/// window behind be used first, or comes back.
#[test]
fn settings_of_another_version_ask_once() {
    for keep in [true, false] {
        let dir =
            std::env::temp_dir().join(format!("murmel-app-carry-{}-{keep}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = "format = \"murmelcraft.settings\"\nversion = \"1.0.0\"\ntheme = \"light\"\n";
        std::fs::write(dir.join("settings.toml"), old).unwrap();
        let mut h = harness();
        assert!(!named(&h, "Keep my settings"), "no folder, no question");
        let (st, _, _) = murmel_engine::settings::load(&dir, false);
        h.state_mut().session.config_dir = Some(dir.clone());
        murmel_tools::units::apply_settings(&mut h.state_mut().session, st);
        h.run_steps(3);
        assert!(named(&h, "Keep my settings"));
        assert_eq!(problems(&h), Vec::<String>::new(), "the question");
        let answer = ["Start with the built-in settings", "Keep my settings"][usize::from(keep)];
        h.get_by_label(answer).click();
        h.run_steps(3);
        assert!(!named(&h, "Keep my settings"), "asked once");
        let light = h.state().session.theme == murmel_engine::Theme::Light;
        assert_eq!(light, keep);
        let (st, _, _) = murmel_engine::settings::load(&dir, false);
        assert_eq!(
            st.version.as_deref(),
            Some(murmel_engine::settings::VERSION)
        );
        assert!(dir.join("settings-1.0.0.toml").exists(), "a copy stays");
        let _ = std::fs::remove_dir_all(dir);
    }
}
