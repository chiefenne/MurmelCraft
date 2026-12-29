//! 2D blocks in the window: while a `blocks.json` of KoflCraft's 2D
//! mesher is open ([`murmel_engine::flat`]) the main view is turned flat
//! to it (a drag pans, the wheel zooms, nothing turns), the numbers of
//! the blocks and corners stand on them as in KoflCraft's picture, and
//! the Blocking panel lists the blocks. A click in the view or on a row
//! selects; every control calls a `block.*` tool.

use egui::{Align2, FontId, Pos2, Rect, RichText, Role, Ui, WidgetInfo};
use murmel_engine::Camera;
use murmel_engine::flat::{Flat, FlatPick};
use serde_json::{Value, json};

use crate::app::MurmelApp;
use crate::style::color;

/// A number stands on its block, or beside its corner, when it has this
/// many pixels about it; zooming in brings the rest. The number of a
/// selected item always shows.
const BLOCK_ROOM: f32 = 22.0;
const CORNER_ROOM: f32 = 26.0;
/// The height of the foot row.
const FOOT: f32 = 40.0;

/// The points with at least `room` to every point kept before them and
/// to those `taken`.
fn with_room(points: &[Option<Pos2>], room: f32, taken: &[Pos2]) -> Vec<bool> {
    let mut kept = taken.to_vec();
    points
        .iter()
        .map(|p| {
            let Some(p) = p else { return false };
            let free = kept.iter().all(|q| q.distance(*p) >= room);
            if free {
                kept.push(*p);
            }
            free
        })
        .collect()
}

impl MurmelApp {
    /// The 2D blocks while the Blocking panel shows them: the view is
    /// flat.
    pub(crate) fn flat(&self) -> Option<&Flat> {
        self.session.flat.as_ref().filter(|_| self.show_blocking)
    }

    /// Keep the view straight to the 2D blocks: whatever turned it (a
    /// key, the cube, a flight to a view), it lies flat again.
    pub(crate) fn hold_flat(&mut self) {
        if self.flat().is_some() {
            self.session.flat_view();
            self.flight = None;
        }
    }

    /// The numbers of the blocks, and of the corners beside their marks.
    pub(crate) fn flat_overlay(&self, ui: &Ui, rect: Rect, cam: &Camera, dark: bool) {
        let Some(f) = self.flat() else { return };
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let project = cam.projector([0.0; 3], 1.0, aspect);
        let screen = |p: [f64; 3]| {
            project(p)
                .map(|[x, y]| {
                    Pos2::new(
                        rect.left() + ((x + 1.0) * 0.5) as f32 * rect.width(),
                        rect.top() + ((1.0 - y) * 0.5) as f32 * rect.height(),
                    )
                })
                .filter(|p| rect.contains(*p))
        };
        let palette = self.session.tokens.palette(dark);
        let field = &self.session.tokens.mesh.field;
        let (text, bg) = (color(palette.text_primary), color(palette.bg_panel));
        let selected = color(self.session.tokens.mesh.selection);
        let painter = ui.painter_at(rect);
        let number = |at: Pos2, anchor: Align2, n: usize, size: f32, ink, on: bool| {
            let font = FontId::proportional(size);
            let galley = painter.layout_no_wrap(n.to_string(), font, ink);
            let r = anchor.anchor_size(at, galley.size());
            let edge = if on {
                selected
            } else {
                egui::Color32::TRANSPARENT
            };
            painter.rect(
                r.expand2(egui::vec2(3.0, 0.0)),
                3.0,
                bg.gamma_multiply(0.85),
                egui::Stroke::new(1.0, edge),
                egui::StrokeKind::Outside,
            );
            painter.galley(r.min, galley, ink);
        };
        let blocks: Vec<_> = f.blocks.iter().map(|b| screen(b.middle)).collect();
        let corners: Vec<_> = f.corners.iter().map(|c| screen(c.at)).collect();
        let corner_ink = if dark {
            color(field.block_edge)
        } else {
            color(field.block_corner)
        };
        // the blocks' numbers first, the corners' where these leave room,
        // and what is selected over all
        let block_room = with_room(&blocks, BLOCK_ROOM, &[]);
        let taken: Vec<Pos2> = blocks
            .iter()
            .zip(&block_room)
            .filter_map(|(at, room)| at.filter(|_| *room))
            .collect();
        let corner_room = with_room(&corners, CORNER_ROOM, &taken);
        for on in [false, true] {
            for (k, at) in corners.iter().enumerate() {
                let lit = f.selection.contains(&FlatPick::Corner(k + 1));
                if let Some(at) = at.filter(|_| lit == on && (corner_room[k] || on)) {
                    let beside = at + egui::vec2(9.0, -4.0);
                    number(beside, Align2::LEFT_BOTTOM, k + 1, 10.0, corner_ink, on);
                }
            }
            for (k, at) in blocks.iter().enumerate() {
                let lit = f.selection.contains(&FlatPick::Block(k + 1));
                if let Some(at) = at.filter(|_| lit == on && (block_room[k] || on)) {
                    number(at, Align2::CENTER_CENTER, k + 1, 13.0, text, on);
                }
            }
        }
    }

    /// The panel's body for 2D blocks: the file, what the mouse does, the
    /// selection, the blocks, and Close.
    pub(crate) fn flat_panel(&mut self, ui: &mut Ui) {
        let p = self.palette(ui.ctx()).clone();
        let Some(f) = self.session.flat.as_ref() else {
            return;
        };
        let secondary = color(p.text_secondary);
        let name = f
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let line = self.i18n.tr_args(
            "blocking-file",
            &[
                ("name", name.into()),
                ("blocks", f.blocks.len().into()),
                ("corners", f.corners.len().into()),
            ],
        );
        ui.label(RichText::new(line).color(color(p.text_primary)));
        let line = self
            .i18n
            .tr_args("flat-cells", &[("cells", f.cells().into())]);
        ui.label(RichText::new(line).small().color(secondary));
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        let body = (ui.available_height() - FOOT).max(120.0);
        let width = ui.available_width();
        ui.allocate_ui(egui::vec2(width, body), |ui| {
            ui.set_min_height(body);
            egui::ScrollArea::vertical()
                .id_salt("flat-body")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(self.i18n.tr("flat-mouse"))
                            .small()
                            .color(secondary),
                    );
                    self.flat_selection(ui, f, &mut calls);
                    self.flat_blocks(ui, f, &mut calls);
                });
        });
        ui.separator();
        ui.horizontal(|ui| {
            let b = ui.button(self.i18n.tr("blocking-close"));
            if self.tip(b, "block.close").clicked() {
                calls.push(("block.close", json!({})));
            }
        });
        for (tool, input) in calls {
            self.call(tool, input);
        }
    }

    /// The selected items, each with what the engineer asks of it.
    fn flat_selection(&self, ui: &mut Ui, f: &Flat, calls: &mut Vec<(&'static str, Value)>) {
        let p = self.palette(ui.ctx()).clone();
        self.section(ui, "blocking-selection");
        if f.selection.is_empty() {
            ui.label(
                RichText::new(self.i18n.tr("flat-selection-none"))
                    .small()
                    .color(color(p.text_secondary)),
            );
            return;
        }
        for item in f.selection.iter().take(12) {
            let line = match *item {
                FlatPick::Block(n) => {
                    let b = &f.blocks[n - 1];
                    let corners: Vec<String> = b.corners.iter().map(|c| c.to_string()).collect();
                    self.i18n.tr_args(
                        "flat-block",
                        &[
                            ("n", n.into()),
                            ("i", b.cells[0].into()),
                            ("j", b.cells[1].into()),
                            ("corners", corners.join(", ").into()),
                            ("quality", format!("{:.2}", b.least).into()),
                        ],
                    )
                }
                FlatPick::Corner(n) => {
                    let c = &f.corners[n - 1];
                    let place = match (c.held, c.on_wall) {
                        (true, _) => "flat-corner-held",
                        (false, true) => "flat-corner-wall",
                        (false, false) => "flat-corner-free",
                    };
                    self.i18n.tr_args(
                        "flat-corner",
                        &[
                            ("n", n.into()),
                            ("x", format!("{:.5}", c.local[0]).into()),
                            ("y", format!("{:.5}", c.local[1]).into()),
                            ("unit", f.unit().into()),
                            ("place", self.i18n.tr(place).into()),
                        ],
                    )
                }
            };
            ui.label(RichText::new(line).small());
        }
        if f.selection.len() > 12 {
            ui.label(RichText::new(format!("… {}", f.selection.len() - 12)).small());
        }
        let r = ui.small_button(self.i18n.tr("blocking-selection-clear"));
        if self.tip(r, "block.select").clicked() {
            calls.push(("block.select", json!({"clear": true})));
        }
    }

    /// Each block with its cells; one with poor cells says so. A click
    /// selects.
    fn flat_blocks(&self, ui: &mut Ui, f: &Flat, calls: &mut Vec<(&'static str, Value)>) {
        let p = self.palette(ui.ctx()).clone();
        self.section(ui, "blocking-blocks");
        for (k, b) in f.blocks.iter().enumerate() {
            let on = f.selection.contains(&FlatPick::Block(k + 1));
            let key = if b.flagged {
                "flat-block-row-poor"
            } else {
                "flat-block-row"
            };
            let line = self.i18n.tr_args(
                key,
                &[
                    ("n", (k + 1).into()),
                    ("i", b.cells[0].into()),
                    ("j", b.cells[1].into()),
                    ("quality", format!("{:.2}", b.least).into()),
                ],
            );
            let mut text = RichText::new(line.clone());
            if b.flagged {
                text = text.color(color(p.status_warn));
            }
            let r = ui.selectable_label(on, text);
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, line.clone()));
            if self.tip(r, "block.select").clicked() {
                let add = ui.input(|i| i.modifiers.shift);
                let id = FlatPick::Block(k + 1).id();
                calls.push(("block.select", json!({"items": [id], "add": add})));
            }
        }
    }
}
