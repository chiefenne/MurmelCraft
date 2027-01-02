//! The menu bar: File, Edit, View, Display, Results, Boundaries, Tools,
//! Window and Help. The menus hold a curated choice of the commands of
//! [`crate::commands`] (the maintainer's card of 2026-11-25: the common
//! ones; every command stays in the palette and keeps its keys), so a
//! menu item, its key and its palette entry always call the same tool.
//!
//! The table is data: the window draws it, `docs/menus.md` is generated
//! from it, and the tests check that every entry names a command.

use std::fmt::Write;

use crate::commands::{Command, commands, english};

/// One entry of a menu.
#[derive(Clone, Debug)]
pub enum Entry {
    /// A command, by id.
    Command(&'static str),
    /// Every command whose id starts with this prefix, in the order of
    /// the command table (the render modes, the colour maps).
    Each(&'static str),
    /// A submenu: translation key of its name and its entries.
    Sub(&'static str, Vec<Entry>),
    /// A line between groups of entries.
    Separator,
    /// The files opened lately (`recent.list`), filled in by the window.
    Recent,
}

/// One menu of the bar.
#[derive(Clone, Debug)]
pub struct Menu {
    /// `file`, `edit`, …; the translation key of its name is `menu-<id>`.
    pub id: &'static str,
    pub entries: Vec<Entry>,
}

impl Menu {
    pub fn label_key(&self) -> String {
        format!("menu-{}", self.id)
    }
}

use Entry::{Command as C, Each, Separator as S, Sub};

/// The menus, left to right.
pub fn menus() -> Vec<Menu> {
    vec![
        Menu {
            id: "file",
            entries: vec![
                C("window.open"),
                Sub("menu-recent", vec![Entry::Recent, S, C("recent.clear")]),
                C("window.series_open"),
                C("window.parcels_open"),
                C("window.particles_open"),
                C("window.devices_open"),
                C("window.charts_open"),
                C("window.runs_open"),
                S,
                // Other tools' formats; Open is for our own files.
                Sub(
                    "menu-import",
                    vec![
                        C("window.import"),
                        S,
                        C("window.import_step"),
                        C("window.import_stl"),
                        C("window.import_vtk"),
                        C("window.import_fluent"),
                        C("window.import_openfoam"),
                    ],
                ),
                S,
                C("mesh.close"),
                S,
                C("window.session_save"),
                C("window.session_save_as"),
                S,
                Sub(
                    "menu-export",
                    vec![
                        C("window.export_image"),
                        C("window.export_again"),
                        C("window.export_pdf"),
                        C("window.export_movie"),
                        C("window.screenshot"),
                        C("window.restore_view"),
                        S,
                        C("window.charts_export"),
                        C("window.runs_export"),
                    ],
                ),
                C("window.page_setup"),
                C("window.print"),
                S,
                C("window.quit"),
            ],
        },
        Menu {
            id: "edit",
            entries: vec![
                C("journal.undo"),
                C("journal.redo"),
                C("window.undo_history"),
                S,
                C("window.copy_image"),
                C("window.copy_export_look"),
                S,
                C("window.filter"),
                C("select.clear"),
                S,
                C("window.palette"),
            ],
        },
        Menu {
            id: "view",
            entries: vec![
                C("view.fit"),
                C("view.fit:selection"),
                C("window.zoom_box"),
                C("view.zoom:in"),
                C("view.zoom:out"),
                S,
                Sub(
                    "menu-standard-views",
                    vec![
                        C("view.standard:home"),
                        S,
                        C("view.standard:front"),
                        C("view.standard:back"),
                        C("view.standard:right"),
                        C("view.standard:left"),
                        C("view.standard:top"),
                        C("view.standard:bottom"),
                        S,
                        C("view.standard:front_right_top"),
                        C("view.standard:front_left_top"),
                        C("view.standard:back_right_top"),
                        C("view.standard:back_left_top"),
                    ],
                ),
                Sub("menu-projection", vec![Each("view.projection:")]),
                Sub("menu-render-mode", vec![Each("display.render_mode:")]),
                Sub(
                    "menu-render",
                    vec![
                        C("window.render"),
                        C("window.render_window"),
                        C("window.sky_open"),
                        S,
                        Each("render.set:"),
                    ],
                ),
                Sub(
                    "menu-saved-views",
                    vec![
                        C("window.save_view"),
                        C("views.go:next"),
                        C("views.go:previous"),
                    ],
                ),
                S,
                Sub("menu-theme", vec![Each("settings.set_theme:")]),
                Sub("menu-view-cube", vec![Each("settings.set_view_cube:")]),
            ],
        },
        Menu {
            id: "display",
            entries: vec![
                Sub("menu-color-by", vec![Each("display.color_by:")]),
                Sub(
                    "menu-patch-colors",
                    vec![
                        C("display.color_switch:selection"),
                        C("display.color_switch:walls_off"),
                        C("display.color_switch:all_on"),
                        S,
                        C("settings.patch_colors:forget_all"),
                    ],
                ),
                Sub(
                    "menu-quality",
                    vec![C("display.threshold:worst"), C("display.threshold:clear")],
                ),
                S,
                C("display.visibility:hide"),
                C("display.visibility:isolate"),
                C("display.visibility:show_all"),
                C("display.handles:toggle"),
                S,
                Sub(
                    "menu-region",
                    vec![
                        C("region.set:toggle"),
                        C("region.set:cut"),
                        C("region.set:picked"),
                        C("region.set:zone"),
                        C("region.set:patch"),
                        S,
                        C("region.clear"),
                        C("region.clear:all"),
                    ],
                ),
            ],
        },
        Menu {
            id: "geometry",
            entries: vec![
                C("geometry.set:toggle"),
                C("geometry.set:see-through"),
                Sub("menu-geometry-look", vec![Each("geometry.set:look-")]),
                Sub(
                    "menu-mesh-surface",
                    vec![
                        C("geometry.surface:toggle"),
                        C("geometry.surface:outer_only"),
                        S,
                        Each("geometry.surface:lines-"),
                        S,
                        Each("geometry.surface:color-"),
                    ],
                ),
                Sub("menu-geometry-on-results", vec![Each("display.mesh_look:")]),
                Sub(
                    "menu-sides",
                    vec![
                        C("display.sides:toggle"),
                        C("display.sides:mesh"),
                        C("display.sides:swap"),
                    ],
                ),
                S,
                C("window.geometry_add"),
                C("window.scenery_add"),
                C("geometry.remove"),
                C("geometry.remove:all"),
                S,
                Sub(
                    "menu-porous",
                    vec![
                        C("window.porous"),
                        C("window.porous_window"),
                        C("porous.new:tpms"),
                        C("porous.new:honeycomb"),
                        C("window.porous_open"),
                        C("window.porous_save"),
                        S,
                        C("porous.house"),
                        C("window.porous_house"),
                        C("porous.set:solid"),
                        C("porous.unhouse"),
                        S,
                        C("window.porous_grading"),
                        C("porous.grade:none"),
                        S,
                        C("window.porous_surface"),
                        C("porous.set:toggle"),
                        C("porous.close"),
                    ],
                ),
                Sub(
                    "menu-clip",
                    vec![
                        C("clip.set:new"),
                        C("clip.set:x"),
                        C("clip.set:y"),
                        C("clip.set:z"),
                        C("clip.set:view"),
                        S,
                        C("clip.set:flip"),
                        C("clip.set:crinkle"),
                        C("clip.set:flat"),
                        C("clip.set:toggle"),
                        C("select.item:next_clip"),
                        S,
                        C("clip.clear"),
                        C("clip.clear:all"),
                    ],
                ),
                Sub(
                    "menu-cutout",
                    vec![
                        C("cutout.set:new"),
                        Each("cutout.set:new-"),
                        S,
                        C("cutout.set:toggle"),
                        C("cutout.set:invert"),
                        Each("cutout.set:targets-"),
                        S,
                        C("cutout.clear"),
                        C("cutout.clear:all"),
                    ],
                ),
            ],
        },
        Menu {
            id: "results",
            entries: vec![
                Sub(
                    "menu-field-style",
                    vec![
                        C("field.style:next_mode"),
                        C("field.style:lines"),
                        C("field.style:reverse"),
                        S,
                        Each("field.style:range-"),
                        S,
                        C("field.style:reset"),
                    ],
                ),
                Sub("menu-colormap", vec![Each("field.style:map-")]),
                C("window.derived"),
                C("window.calculator"),
                S,
                Sub(
                    "menu-slices",
                    vec![
                        C("slice.set:new"),
                        C("slice.set:x"),
                        C("slice.set:y"),
                        C("slice.set:z"),
                        C("slice.set:view"),
                        C("slice.set:series"),
                        C("slice.set:single"),
                        S,
                        C("slice.set:toggle"),
                        C("slice.clear"),
                        C("slice.clear:all"),
                    ],
                ),
                Sub(
                    "menu-iso",
                    vec![
                        C("iso.set:new"),
                        C("iso.set:toggle"),
                        S,
                        C("iso.clear"),
                        C("iso.clear:all"),
                    ],
                ),
                Sub(
                    "menu-surface-values",
                    vec![
                        C("surface.set:new"),
                        C("surface.set:toggle"),
                        S,
                        C("surface.clear"),
                        C("surface.clear:all"),
                    ],
                ),
                Sub(
                    "menu-datum",
                    vec![
                        C("datum.set:new"),
                        Each("datum.set:new-"),
                        C("datum.set:on-geometry"),
                        S,
                        C("datum.set:toggle"),
                        C("datum.clear"),
                        C("datum.clear:all"),
                    ],
                ),
                Sub(
                    "menu-liquid",
                    vec![
                        C("liquid.set:toggle"),
                        S,
                        C("liquid.set:solid"),
                        C("liquid.set:field"),
                        C("liquid.set:thin"),
                        S,
                        C("liquid.clear"),
                    ],
                ),
                Sub(
                    "menu-gas",
                    vec![
                        C("window.gas"),
                        C("gas.set:toggle"),
                        S,
                        Each("gas.set:part-"),
                        S,
                        C("gas.set:fine"),
                        S,
                        C("gas.clear"),
                    ],
                ),
                Sub(
                    "menu-schlieren",
                    vec![
                        C("schlieren.set:toggle"),
                        S,
                        C("schlieren.set:exponential"),
                        C("schlieren.set:knife_edge"),
                        C("schlieren.set:colour"),
                        C("schlieren.set:shadowgraph"),
                        S,
                        C("schlieren.set:line-of-sight"),
                        C("schlieren.set:light-view"),
                        C("schlieren.set:more"),
                        C("schlieren.set:less"),
                        S,
                        C("schlieren.clear"),
                    ],
                ),
                Sub(
                    "menu-arrows",
                    vec![
                        C("arrows.set:toggle"),
                        C("arrows.set:surface"),
                        C("arrows.set:in_plane"),
                        S,
                        C("arrows.set:denser"),
                        C("arrows.set:sparser"),
                        C("arrows.set:longer"),
                        C("arrows.set:shorter"),
                        S,
                        C("arrows.clear"),
                    ],
                ),
                Sub(
                    "menu-streamlines",
                    vec![
                        C("stream.set:toggle"),
                        C("stream.set:tubes"),
                        C("stream.set:arrowheads"),
                        C("stream.set:more"),
                        C("stream.set:fewer"),
                        S,
                        C("stream.clear"),
                        C("stream.clear:all"),
                        S,
                        C("window.ride"),
                        C("ride.set:view"),
                        C("ride.set:horizon"),
                        C("ride.object:shown"),
                        C("ride.set:readout"),
                        C("ride.set:pace"),
                        C("ride.set:wait"),
                        C("ride.stop:here"),
                        C("ride.keep:view"),
                        C("ride.keep:turn"),
                        C("ride.end"),
                        C("ride.clear"),
                    ],
                ),
                Sub(
                    "menu-route",
                    vec![
                        C("window.route"),
                        C("route.point:eye"),
                        C("route.set:new"),
                        C("route.shape:line"),
                        C("route.shape:circle"),
                        C("route.shape:spiral"),
                        C("route.shape:free"),
                        S,
                        C("window.route_record"),
                        C("window.route_load"),
                        C("window.route_save"),
                        S,
                        C("route.set:closed"),
                        C("route.set:shown"),
                        S,
                        C("route.clear"),
                        C("route.clear:all"),
                    ],
                ),
                Sub(
                    "menu-parcels",
                    vec![
                        C("parcels.set:toggle"),
                        C("parcels.set:size"),
                        C("parcels.clear"),
                    ],
                ),
                Sub(
                    "menu-particles",
                    vec![
                        C("window.particles"),
                        C("particles.set:toggle"),
                        C("particles.set:walls"),
                        C("particles.set:surface"),
                        C("particles.set:thin"),
                        C("particles.set:section"),
                        C("particles.set:slab"),
                        C("particles.clear"),
                    ],
                ),
                Sub(
                    "menu-devices",
                    vec![
                        C("devices.set:toggle"),
                        C("devices.set:surface"),
                        C("devices.set:lines"),
                        C("devices.clear"),
                    ],
                ),
                S,
                Sub(
                    "menu-series",
                    vec![
                        C("series.play:toggle"),
                        Each("series.go:"),
                        S,
                        C("charts.show:toggle"),
                    ],
                ),
            ],
        },
        Menu {
            id: "prepare",
            entries: vec![
                C("window.prepare"),
                Each("window.prepare_step:"),
                Sub("menu-unit", vec![Each("prepare.set_unit:")]),
                Sub("menu-resolution", vec![Each("step.set_resolution:")]),
                Sub(
                    "menu-flow-space",
                    vec![
                        C("flow.propose"),
                        C("window.flow_mark"),
                        C("window.flow_inside"),
                        C("flow.gap:close"),
                        C("flow.gap:keep"),
                        C("flow.use"),
                        S,
                        C("window.flow_save"),
                        C("window.flow_load"),
                    ],
                ),
                S,
                C("heal.repair:safe"),
                C("heal.repair:all"),
                C("solid.set:inside"),
                C("solid.set:distance"),
                C("solid.clear"),
                S,
                C("window.define_patches"),
                Sub("menu-patch-tool", vec![Each("window.patch_tool:")]),
                C("prepare.auto:patches"),
                C("prepare.auto:all"),
                C("patch.clear:all"),
                S,
                C("edge.detect"),
                C("edge.propose"),
                C("edge.set:keep"),
                C("edge.set:relax"),
                C("edge.set:auto"),
                C("feature.small"),
                C("window.feature_next"),
                S,
                C("prepare.undo"),
                C("prepare.redo"),
                S,
                C("window.prepare_save"),
                C("window.patch_save"),
                C("window.patch_load"),
                C("window.patch_export_stl"),
                S,
                C("window.block_new"),
                C("window.block_open"),
                C("window.blocking"),
                C("window.block_save"),
                C("block.close"),
            ],
        },
        Menu {
            id: "tools",
            entries: vec![
                C("window.measure_distance"),
                C("window.measure_angle"),
                C("window.probe"),
                C("window.probe_history"),
                C("measure.remove:selected"),
                C("measure.remove:all"),
                S,
                Sub(
                    "menu-defaults",
                    vec![
                        C("settings.set_default:selected"),
                        C("settings.set_default:view"),
                        C("settings.set_default:field_style"),
                        S,
                        C("settings.reset_default"),
                    ],
                ),
                C("settings.set_agents"),
                S,
                C("window.edit_shortcuts"),
                C("window.spacemouse"),
                C("spacemouse.reconnect"),
                C("window.settings"),
            ],
        },
        Menu {
            id: "window",
            entries: vec![
                C("window.minimize"),
                C("window.fullscreen"),
                S,
                C("window.tree"),
                C("window.properties"),
                C("window.run_monitor"),
                C("window.chat"),
                C("window.chat_window"),
                S,
                C("window.next_region"),
                C("window.previous_region"),
            ],
        },
        Menu {
            id: "help",
            entries: vec![
                C("window.manual"),
                C("window.tricks"),
                C("window.shortcuts"),
                S,
                C("window.help_tools"),
                C("window.help_agents"),
                C("window.report_issue"),
                S,
                C("window.about"),
            ],
        },
    ]
}

/// The commands an entry stands for, from `all`, in table order; empty
/// when an id names no command (a test checks there is none).
pub fn resolve<'a>(entry: &Entry, all: &'a [Command]) -> Vec<&'a Command> {
    match entry {
        Entry::Command(id) => all.iter().filter(|c| c.id == *id).collect(),
        Entry::Each(prefix) => all.iter().filter(|c| c.id.starts_with(prefix)).collect(),
        Entry::Sub(..) | Entry::Separator | Entry::Recent => Vec::new(),
    }
}

/// `docs/menus.md`, printed by `murmel menus --markdown`.
pub fn menus_markdown() -> String {
    let mut out = String::from(
        "# Menus\n\nGenerated by `cargo run -p murmel-cli -- menus --markdown > docs/menus.md`\n\
         from `crates/murmel-tools/src/menus.rs`; a test fails when it is out of date.\n\
         The menus hold the common commands; every command, in a menu or not, is also\n\
         in the command palette (Ctrl + K) and keeps its keys ([keys.md](keys.md)). On macOS\n\
         `Ctrl` is the Command key.\n",
    );
    let all = commands();
    fn entries(out: &mut String, list: &[Entry], depth: usize, all: &[Command]) {
        let pad = "  ".repeat(depth);
        for e in list {
            match e {
                Entry::Separator => {}
                Entry::Recent => {
                    let _ = writeln!(out, "{pad}- *the files opened lately* → `recent.list`");
                }
                Entry::Sub(key, sub) => {
                    let _ = writeln!(out, "{pad}- **{}** ▸", english(key));
                    entries(out, sub, depth + 1, all);
                }
                _ => {
                    for c in resolve(e, all) {
                        let keys = c
                            .keys
                            .iter()
                            .map(|k| format!("`{}`", k.replace('+', " + ")))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let tool = c.tool().map(|t| format!(" → `{t}`")).unwrap_or_default();
                        let keys = if keys.is_empty() {
                            String::new()
                        } else {
                            format!(" {keys}")
                        };
                        let _ = writeln!(out, "{pad}- {}{keys}{tool}", english(&c.label_key));
                    }
                }
            }
        }
    }
    for m in menus() {
        let _ = writeln!(out, "\n## {}\n", english(&m.label_key()));
        entries(&mut out, &m.entries, 0, &all);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(list: &[Entry], f: &mut impl FnMut(&Entry)) {
        for e in list {
            f(e);
            if let Entry::Sub(_, sub) = e {
                walk(sub, f);
            }
        }
    }

    /// Invariant: every menu entry names at least one command, no command
    /// sits in two places, and every menu and submenu name is translated.
    /// Breaks when a command is renamed or removed and its menu entry
    /// stays (the item would vanish from the menu without a word), or a
    /// command is put in twice. The window test only opens the menus.
    #[test]
    fn every_entry_names_a_command_once() {
        let all = commands();
        let mut seen: Vec<String> = Vec::new();
        for m in menus() {
            assert_ne!(english(&m.label_key()), m.label_key(), "{}", m.id);
            walk(&m.entries, &mut |e| match e {
                Entry::Sub(key, sub) => {
                    assert_ne!(english(key), *key, "{key} untranslated");
                    assert!(!sub.is_empty(), "{key} is empty");
                }
                Entry::Separator | Entry::Recent => {}
                _ => {
                    let found = resolve(e, &all);
                    assert!(!found.is_empty(), "{e:?} names no command");
                    for c in found {
                        assert!(!seen.contains(&c.id), "{} is in two places", c.id);
                        seen.push(c.id.clone());
                    }
                }
            });
        }
        assert!(seen.len() > 100, "{}", seen.len());
    }

    /// Invariant: File ▸ Open names only our own files and Import holds
    /// the formats of other tools, with no default key (the maintainer's
    /// cards of 2026-11-25); a key set for the old `window.open_folder`
    /// still reaches the OpenFOAM import. Breaks if OpenFOAM came back
    /// beside Open, or a renamed command lost someone's binding.
    #[test]
    fn import_holds_other_tools_formats() {
        let file = menus().into_iter().find(|m| m.id == "file").unwrap();
        let import = file
            .entries
            .iter()
            .find_map(|e| match e {
                Entry::Sub("menu-import", sub) => Some(sub.clone()),
                _ => None,
            })
            .expect("File ▸ Import");
        let ids: Vec<&str> = import
            .iter()
            .filter_map(|e| match e {
                Entry::Command(id) => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(
            ids,
            [
                "window.import",
                "window.import_step",
                "window.import_stl",
                "window.import_vtk",
                "window.import_fluent",
                "window.import_openfoam"
            ]
        );
        let all = commands();
        for id in &ids {
            let c = all.iter().find(|c| c.id == *id).unwrap();
            assert!(c.keys.is_empty(), "{id} has a default key");
        }
        for e in &file.entries {
            if let Entry::Command(id) = e {
                let c = all.iter().find(|c| c.id == *id).unwrap();
                assert!(!english(&c.label_key).contains("OpenFOAM"), "{id}");
            }
        }
        assert!(
            !file
                .entries
                .iter()
                .any(|e| matches!(e, Entry::Command("window.session_load"))),
            "Open… loads sessions"
        );
        let mut map = murmel_engine::keys::KeyMap::new();
        map.insert("window.open_folder".into(), vec!["Ctrl+Shift+O".into()]);
        let c = crate::commands::with_keys(&map)
            .into_iter()
            .find(|c| c.id == "window.import_openfoam")
            .unwrap();
        assert_eq!(c.keys, ["Ctrl+Shift+O"]);
    }

    /// Invariant: docs/menus.md is what `murmel menus --markdown` prints.
    #[test]
    fn menus_md_is_up_to_date() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let doc = std::fs::read_to_string(root.join("docs/menus.md")).unwrap_or_default();
        assert!(
            doc == menus_markdown(),
            "docs/menus.md is out of date; run `cargo run -p murmel-cli -- menus --markdown > docs/menus.md`"
        );
    }
}
