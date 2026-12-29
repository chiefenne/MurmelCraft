//! 2D blocks in the window: while a `blocks.json` of KoflCraft's 2D
//! mesher is open ([`murmel_engine::flat`]) the main view is turned flat
//! to it (a drag pans, the wheel zooms, nothing turns), the numbers of
//! the blocks and corners stand on them as in KoflCraft's picture, and
//! the Blocking panel lists the blocks. A click in the view or on a row
//! selects. A drag from a corner moves it, and the panel takes its
//! coordinates and the cells of a selected block; the cells are made
//! again when the drag ends or the value is done, as a change takes a
//! moment. Every control calls a `block.*` tool.

use egui::{Align2, FontId, Pos2, Rect, RichText, Role, Ui, WidgetInfo};
use murmel_engine::Camera;
use murmel_engine::flat::{Flat, FlatPick, SplitLine};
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

/// A corner dragged in the flat view: where the drag began and where the
/// pointer is, in the section's coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CornerDrag {
    pub(crate) corner: usize,
    from: [f64; 2],
    to: [f64; 2],
}

/// A split of a 2D block, as KoflCraft is asked for it: near a place, or
/// in the middle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Split {
    block: usize,
    line: SplitLine,
    at: Option<[f64; 2]>,
    row: bool,
}

/// What a menu of a 2D block has under the pointer, and what was picked.
pub(crate) type MenuPick = (Option<Split>, Option<Value>);

/// Two values being typed or dragged in the panel, for the item and the
/// state of the blocks they were begun on.
pub(crate) type Draft = Option<(FlatPick, u64, [f64; 2])>;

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

    /// Where a point of the window lies in the section.
    fn flat_under(&self, at: Pos2, rect: Rect) -> Option<[f64; 2]> {
        let aspect = (rect.width() / rect.height().max(1.0)) as f64;
        let ndc = crate::viewport::ndc(at, rect);
        self.flat()?.under(&self.session.camera, ndc, aspect)
    }

    /// A primary drag that starts on a corner moves it, not the view.
    pub(crate) fn flat_drag_start(&mut self, at: Pos2, rect: Rect) -> bool {
        let Some(from) = self.flat_under(at, rect) else {
            return false;
        };
        let size = [rect.width() as f64, rect.height() as f64];
        let ndc = crate::viewport::ndc(at, rect);
        let on = self
            .flat()
            .and_then(|f| f.pick(&self.session.camera, ndc, size));
        let Some(FlatPick::Corner(corner)) = on else {
            return false;
        };
        let id = FlatPick::Corner(corner).id();
        self.call("block.select", json!({"items": [id]}));
        self.flat_drag = Some(CornerDrag {
            corner,
            from,
            to: from,
        });
        true
    }

    pub(crate) fn flat_drag_to(&mut self, at: Pos2, rect: Rect) {
        if let Some(to) = self.flat_under(at, rect)
            && let Some(d) = &mut self.flat_drag
        {
            d.to = to;
        }
    }

    /// The drop: the corner goes as far as the pointer went.
    pub(crate) fn flat_drag_end(&mut self) {
        let Some(d) = self.flat_drag.take() else {
            return;
        };
        let by = [d.to[0] - d.from[0], d.to[1] - d.from[1]];
        self.call(
            "block.change",
            json!({"changes": [{"move": {"corner": d.corner, "by": by}}]}),
        );
    }

    /// While a corner is dragged: the blocks about it as they would lie,
    /// their edges drawn straight, and what a wall does with it.
    fn flat_drag_overlay(
        &self,
        ui: &Ui,
        rect: Rect,
        f: &Flat,
        screen: &dyn Fn([f64; 3]) -> Option<Pos2>,
        dark: bool,
    ) {
        let Some(d) = self.flat_drag else { return };
        let Some(c) = f.corners.get(d.corner - 1) else {
            return;
        };
        let to = [0, 1].map(|k| c.local[k] + d.to[k] - d.from[k]);
        let Some(at) = screen(f.edited.section.plane.global(to, 0.0)) else {
            return;
        };
        let mc = *self.session.tokens.measure.colors(dark);
        let (line, halo) = (color(mc.line), color(mc.halo));
        let painter = ui.painter_at(rect);
        for b in &f.blocks {
            let Some(k) = b.corners.iter().position(|n| *n == d.corner) else {
                continue;
            };
            let n = b.corners.len();
            for other in [b.corners[(k + 1) % n], b.corners[(k + n - 1) % n]] {
                if let Some(o) = f.corners.get(other - 1).and_then(|c| screen(c.at)) {
                    painter.line_segment([at, o], egui::Stroke::new(3.0, halo));
                    painter.line_segment([at, o], egui::Stroke::new(1.5, line));
                }
            }
        }
        painter.circle(at, 5.0, line, egui::Stroke::new(1.5, halo));
        if c.on_wall {
            let palette = self.session.tokens.palette(dark);
            let style = crate::measure::Style {
                line,
                probe: color(mc.probe),
                halo,
                text: color(palette.text_primary),
                bg: color(palette.bg_panel).gamma_multiply(0.92),
            };
            crate::measure::label(
                &painter,
                &style,
                line,
                at + egui::vec2(12.0, 10.0),
                &self.i18n.tr("flat-slides"),
                true,
                false,
            );
        }
    }

    /// A right click on a 2D block: it is selected, and the menu is for it.
    pub(crate) fn flat_menu_at(&mut self, at: Pos2, rect: Rect) {
        let place = self.flat_under(at, rect);
        let on = place.and_then(|at| Some((self.flat()?.block_at(at)?, at)));
        self.flat_menu = on;
        if let Some((block, _)) = on {
            let id = FlatPick::Block(block).id();
            self.call("block.select", json!({"items": [id]}));
        }
    }

    /// The entries of a 2D block: split it or its whole row by an upright
    /// or a level line, near a place or in the middle, or delete it. The
    /// line of the entry under the pointer is drawn in the view. Gives
    /// that split, and the change picked, for [`Self::flat_menu_done`].
    pub(crate) fn flat_menu(&self, ui: &mut Ui, block: usize, at: Option<[f64; 2]>) -> MenuPick {
        let Some((f, b)) = self
            .flat()
            .and_then(|f| Some((f, f.blocks.get(block.checked_sub(1)?)?)))
        else {
            return (None, None);
        };
        let name = [("n", block.into())];
        ui.label(RichText::new(self.i18n.tr_args("flat-menu-block", &name)).strong());
        // which of the two lines stands upright on the screen
        let project = self.session.camera.projector([0.0; 3], 1.0, 1.0);
        let steep = |a: usize, z: usize| {
            let at = |k: usize| project(f.corners.get(b.corners.get(k)? - 1)?.at);
            let (a, z) = (at(a)?, at(z)?);
            Some((z[1] - a[1]).abs().atan2((z[0] - a[0]).abs()))
        };
        // a line across runs like the sides 1 and 3, one along like 0 and 2
        let across = steep(1, 2) >= steep(0, 1);
        let (upright, level) = match across {
            true => (SplitLine::Across, SplitLine::Along),
            false => (SplitLine::Along, SplitLine::Across),
        };
        let (mut wish, mut call) = (None, None);
        for (key, line, row) in [
            ("flat-split-upright", upright, false),
            ("flat-split-level", level, false),
            ("flat-split-row-upright", upright, true),
            ("flat-split-row-level", level, true),
        ] {
            let cut = f.cut(block, line, at, row);
            let n = cut.as_ref().map_or(0, |c| c.lines.len());
            let label = self.i18n.tr_args(key, &[("n", n.into())]);
            let r = ui
                .add_enabled(cut.is_some(), egui::Button::new(label))
                .on_disabled_hover_text(self.i18n.tr("flat-split-few"));
            if r.hovered() || r.has_focus() {
                wish = Some(Split {
                    block,
                    line,
                    at,
                    row,
                });
            }
            if let Some(cut) = cut
                && r.clicked()
            {
                let split = json!({"block": block, "line": line, "at": cut.share, "row": row});
                call = Some(json!({ "split": split }));
            }
        }
        let r = ui
            .button(self.i18n.tr("flat-delete"))
            .on_hover_text(self.i18n.tr("flat-delete-hint"));
        if r.clicked() {
            call = Some(json!({"delete": {"block": block}}));
        }
        if call.is_some() {
            ui.close();
        }
        (wish, call)
    }

    pub(crate) fn flat_menu_done(&mut self, ctx: &egui::Context, (wish, call): MenuPick) {
        if let Some(wish) = wish {
            self.flat_split = Some((ctx.cumulative_pass_nr(), wish));
            ctx.request_repaint();
        }
        if let Some(change) = call {
            (self.flat_split, self.flat_menu) = (None, None);
            self.call("block.change", json!({"changes": [change]}));
        }
    }

    /// Where the split under the pointer in the menu would run.
    fn flat_split_overlay(
        &self,
        ui: &Ui,
        rect: Rect,
        f: &Flat,
        screen: &dyn Fn([f64; 3]) -> Option<Pos2>,
        dark: bool,
    ) {
        let Some((pass, s)) = self.flat_split else {
            return;
        };
        if pass + 1 < ui.ctx().cumulative_pass_nr() {
            return;
        }
        let Some(cut) = f.cut(s.block, s.line, s.at, s.row) else {
            return;
        };
        let mc = self.session.tokens.measure.colors(dark);
        let painter = ui.painter_at(rect);
        for (width, ink) in [(4.5, color(mc.halo)), (2.5, color(mc.line))] {
            for line in &cut.lines {
                let points = line.iter().filter_map(|p| screen(*p)).collect();
                painter.line(points, egui::Stroke::new(width, ink));
            }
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
        self.flat_drag_overlay(ui, rect, f, &screen, dark);
        self.flat_split_overlay(ui, rect, f, &screen, dark);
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
        if f.unsaved() {
            let line = self.i18n.tr("flat-unsaved");
            ui.label(RichText::new(line).small().color(color(p.status_warn)));
        }
        let mut draft = None;
        let mut menu: MenuPick = (None, None);
        let mut save = false;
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
                    draft = self.flat_values(ui, f, &mut calls);
                    if let [FlatPick::Block(n)] = f.selection[..] {
                        ui.menu_button(self.i18n.tr("flat-split-menu"), |ui| {
                            menu = self.flat_menu(ui, n, None);
                        });
                    }
                    if !f.notes.is_empty() || !f.along.is_empty() {
                        self.section(ui, "flat-notes");
                        if !f.along.is_empty() {
                            let blocks: Vec<_> = f.along.iter().map(|n| n.to_string()).collect();
                            let line = self.i18n.tr_args(
                                "flat-along",
                                &[
                                    ("n", blocks.len().into()),
                                    ("blocks", blocks.join(", ").into()),
                                ],
                            );
                            ui.label(RichText::new(line).small());
                        }
                        for n in &f.notes {
                            ui.label(RichText::new(n).small());
                        }
                    }
                    self.flat_blocks(ui, f, &mut calls);
                });
        });
        ui.separator();
        ui.horizontal(|ui| {
            let (undo, redo) = f.steps();
            for (tool, key, n) in [
                ("block.undo", "blocking-undo", undo),
                ("block.redo", "blocking-redo", redo),
            ] {
                let label = self.i18n.tr(key);
                let b = ui.add_enabled(n > 0, egui::Button::new(&label));
                if self.tip_as(b, tool, Some(label), None).clicked() {
                    calls.push((tool, json!({})));
                }
            }
            let b = ui.button(self.i18n.tr("blocking-save"));
            save = self.tip(b, "block.save").clicked();
            let b = ui.button(self.i18n.tr("blocking-close"));
            if self.tip(b, "block.close").clicked() {
                calls.push(("block.close", json!({})));
            }
        });
        self.flat_draft = draft;
        self.flat_menu_done(ui.ctx(), menu);
        if save {
            self.block_save();
        }
        for (tool, input) in calls {
            self.call(tool, input);
        }
    }

    /// The values of the one selected item: the cells of a block along
    /// its two directions, named by the corners they run between, or the
    /// coordinates of a corner. Done (Enter, or the drag let go) they are
    /// a change; gives the values still being set.
    fn flat_values(&self, ui: &mut Ui, f: &Flat, calls: &mut Vec<(&'static str, Value)>) -> Draft {
        let [item] = f.selection[..] else { return None };
        let (now, labels) = match item {
            FlatPick::Block(n) => {
                let b = &f.blocks[n - 1];
                let side = |a: usize, z: usize| {
                    let (a, z) = (b.corners.get(a)?, b.corners.get(z)?);
                    Some(self.i18n.tr_args(
                        "flat-cells-between",
                        &[("a", (*a).into()), ("b", (*z).into())],
                    ))
                };
                (b.cells.map(|c| c as f64), [side(0, 1)?, side(1, 2)?])
            }
            FlatPick::Corner(n) => {
                let unit = f.unit();
                let label = |axis: &str| format!("{axis} ({unit})");
                (f.corners[n - 1].local, [label("x"), label("y")])
            }
        };
        let mut v = match self.flat_draft {
            Some((of, revision, v)) if of == item && revision == f.revision => v,
            _ => now,
        };
        let size = f.size();
        let frame = ui.visuals().widgets.noninteractive.bg_stroke;
        let mut done = false;
        for (k, label) in labels.into_iter().enumerate() {
            ui.horizontal(|ui| {
                // a frame says that the number can be set
                ui.visuals_mut().widgets.inactive.bg_stroke = frame;
                let l = ui.label(RichText::new(label).small());
                let drag = match item {
                    // the counts are even: every cell of a block is split
                    FlatPick::Block(_) => egui::DragValue::new(&mut v[k])
                        .range(2..=murmel_engine::blocking::MAX_CELLS)
                        .speed(0.2)
                        .max_decimals(0),
                    FlatPick::Corner(_) => egui::DragValue::new(&mut v[k])
                        .speed(1e-3 * size)
                        .max_decimals(6),
                };
                let r = self.tip(ui.add(drag), "block.change").labelled_by(l.id);
                done |= r.drag_stopped() || r.lost_focus();
            });
        }
        if v == now {
            return None;
        }
        if !done {
            return Some((item, f.revision, v));
        }
        let change = match item {
            FlatPick::Block(n) => {
                let cells = v.map(|c| c.round() as usize);
                json!({"cells": {"block": n, "cells": cells}})
            }
            // only the way of the value that was set: the corner's place
            // is shown a little beside the one a move is counted from
            FlatPick::Corner(n) => {
                let by = [0, 1].map(|k| v[k] - now[k]);
                json!({"move": {"corner": n, "by": by}})
            }
        };
        calls.push(("block.change", json!({"changes": [change]})));
        None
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
