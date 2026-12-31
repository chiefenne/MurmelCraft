//! The SpaceMouse in the window: the sources of `murmel-input` run while
//! the SpaceMouse is enabled (Settings), each frame the cap is moved the
//! window calls `view.move6` (one undo step per gesture, as one mouse
//! drag), and a button pressed runs the command whose key it is
//! (`SpaceMouse1`, `SpaceMouse2`, …, with the modifiers held).
//!
//! The connection: the sources start once the window first has the focus
//! (registering with the 3Dconnexion driver while the program is still
//! coming to the front did not always take on the maintainer's iMac), and
//! while the driver has neither named its device nor sent a state, the
//! window connects again, as switching the SpaceMouse off and on does: a
//! few times, further apart each time, and whenever the window gets the
//! focus back. `spacemouse.reconnect` (Settings ▸ Reconnect SpaceMouse,
//! a key of its own) does the same by hand.

use murmel_engine::spacemouse::Pivot;
use murmel_input::sources::{self, Sources, Which};
use murmel_input::{Event, Map, Source, Wake};
use serde_json::json;

use crate::app::MurmelApp;

/// The gesture's undo step stays open this long after the cap rests.
pub const PUCK_PAUSE: f64 = 0.25;
/// A state older than this is taken as rest (a lost release).
const STALE_S: f64 = 2.0;
/// After a connection, the window asks the driver for its device this
/// long later, then twice and four times as long after each retry.
pub const RETRY_S: f64 = 1.5;
/// Retries by the window itself after a connection that did not answer.
pub const MAX_RETRIES: u32 = 3;

/// The SpaceMouse's state in the window.
#[derive(Default)]
pub struct Puck {
    sources: Option<Sources>,
    /// The last axes (the puck frame, -1..1), the time they came, and
    /// the buttons held.
    axes: [f64; 6],
    at: f64,
    buttons: u32,
    /// The time of the last step, for its length.
    last_step: Option<f64>,
    /// The gesture's turn point, picked once as it starts (re-picked each
    /// frame, the model would slide under a still cursor and the turn
    /// wobble); `Some(None)` is no point (no mesh shown).
    pivot: Option<Option<[f64; 3]>>,
    /// Until when the gesture's undo step stays open.
    pub until: f64,
    /// A button press waiting for the shortcut editor (it takes it as the
    /// key being recorded).
    pub pressed: Option<u32>,
    /// The highest button pressed so far (the SpaceMouse window offers a
    /// row for each button up to it).
    pub highest_button: u32,
    /// When the sources last started, and the window's own retries since
    /// a start asked for (the first, a reconnect, the focus back).
    started_at: f64,
    pub retries: u32,
    /// Whether the device has sent a state since the sources started, and
    /// whether it was named (connected, or the driver's device query).
    heard: bool,
    named: bool,
    /// Whether the window had the focus last frame.
    was_focused: bool,
}

/// The name the 3Dconnexion driver knows this program by: its
/// executable's (the driver sends motion to the program in front).
fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "murmelcraft".into())
}

/// The key of button `n` (1 = bit 0) with the modifiers held, in the
/// command table's form.
pub fn button_key(n: u32, m: egui::Modifiers) -> String {
    let mut k = String::new();
    for (on, name) in [(m.command, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if on {
            k.push_str(name);
        }
    }
    k.push_str(&format!("SpaceMouse{n}"));
    k
}

impl MurmelApp {
    /// Start or stop the sources as the settings say, take their events,
    /// run pressed buttons and move the camera. Called once per frame.
    pub(crate) fn puck(&mut self, ctx: &egui::Context) {
        let enabled = self.session.spacemouse.enabled;
        let focused = ctx.input(|i| i.focused);
        let focus_back = focused && !self.puck.was_focused;
        self.puck.was_focused = focused;
        if !enabled {
            if self.puck.sources.is_some() {
                self.puck = crate::puck::Puck::default();
                self.puck.was_focused = focused;
                self.session.spacemouse_device = None;
            }
            self.session.spacemouse_reconnect = false;
        } else if std::mem::take(&mut self.session.spacemouse_reconnect) {
            // By hand: a fresh round of retries.
            self.puck.retries = 0;
            self.puck_connect(ctx);
            self.notice = Some(self.i18n.tr("spacemouse-reconnecting"));
            self.notice_since = None;
        } else if self.puck.sources.is_none() {
            if focused {
                self.puck_connect(ctx);
            }
        } else if focus_back && !self.puck.heard && self.puck_uses_driver() {
            // Back in front with a puck that has not moved anything since
            // the last connection: connect again (another program may
            // have held the driver meanwhile).
            self.puck.retries = 0;
            self.puck_connect(ctx);
        } else {
            self.puck_watch(ctx, focused);
        }
        let mut events = Vec::new();
        if let Some(s) = &self.puck.sources {
            while let Ok(e) = s.rx.try_recv() {
                events.push(e);
            }
        }
        for e in events {
            self.puck_event(ctx, e, focused);
        }
        self.session.spacemouse_link.heard = self.puck.heard || self.puck.named;
        self.puck_step(ctx, focused);
    }

    /// (Re)start the sources: the last ones stop first, so the driver's
    /// client is unregistered before it registers again.
    fn puck_connect(&mut self, ctx: &egui::Context) {
        self.puck.sources = None;
        self.session.spacemouse_device = None;
        self.puck.axes = [0.0; 6];
        self.puck.buttons = 0;
        let c = ctx.clone();
        let wake = move || -> Option<Wake> {
            let c = c.clone();
            Some(Box::new(move || c.request_repaint()))
        };
        let s = sources::start(Which::Auto, &app_name(), &wake);
        let link = &mut self.session.spacemouse_link;
        link.attempts += 1;
        link.source = s
            .started
            .iter()
            .find(|(_, r)| r.is_ok())
            .map(|(src, _)| src.key().to_string());
        link.problem = s
            .started
            .iter()
            .find_map(|(_, r)| r.as_ref().err().cloned());
        link.heard = false;
        self.puck.sources = Some(s);
        self.puck.started_at = self.now;
        self.puck.heard = false;
        self.puck.named = false;
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.puck_wait()));
    }

    /// Whether the 3Dconnexion driver is (or should be) the source.
    fn puck_uses_driver(&self) -> bool {
        self.puck
            .sources
            .as_ref()
            .is_some_and(|s| s.started.iter().any(|(src, _)| *src == Source::Driver))
    }

    /// How long after a connection the next check comes.
    fn puck_wait(&self) -> f64 {
        RETRY_S * f64::from(1u32 << self.puck.retries.min(8))
    }

    /// While the driver has neither named its device nor sent a state,
    /// ask it for the device once the wait is over, and connect again if
    /// it names none (up to `MAX_RETRIES` times, further apart each time).
    fn puck_watch(&mut self, ctx: &egui::Context, focused: bool) {
        if self.puck.heard || self.puck.named || !self.puck_uses_driver() {
            return;
        }
        let due = self.puck.started_at + self.puck_wait();
        if self.now < due {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (due - self.now).max(0.05),
            ));
            return;
        }
        let device = self
            .puck
            .sources
            .as_ref()
            .and_then(|s| s.driver())
            .and_then(|d| d.device());
        if device.is_some() {
            self.puck.named = true;
            if self.session.spacemouse_device.is_none() {
                self.session.spacemouse_device = Some((Source::Driver.key().into(), String::new()));
            }
        } else if focused && self.puck.retries < MAX_RETRIES {
            self.puck.retries += 1;
            self.puck_connect(ctx);
        }
    }

    /// Take one event of a source (tests send their own).
    pub(crate) fn puck_event(&mut self, ctx: &egui::Context, e: Event, focused: bool) {
        match e {
            Event::Connected { source, name } => {
                self.puck.named = true;
                self.session.spacemouse_device = Some((source.key().into(), name));
            }
            Event::Disconnected { .. } => {
                self.session.spacemouse_device = None;
                self.puck.axes = [0.0; 6];
            }
            Event::Problem { .. } => {}
            Event::State {
                source,
                raw,
                buttons,
            } => {
                self.puck.heard = true;
                if self.session.spacemouse_device.is_none() {
                    self.session.spacemouse_device = Some((source.key().into(), String::new()));
                }
                self.take_state(ctx, source, &raw, buttons, focused);
            }
        }
    }

    fn take_state(
        &mut self,
        ctx: &egui::Context,
        source: Source,
        raw: &murmel_input::Raw,
        buttons: u32,
        focused: bool,
    ) {
        let a = Map::of(source).apply(raw);
        self.puck.axes = a.map(f64::from);
        self.puck.at = self.now;
        let pressed = buttons & !self.puck.buttons;
        self.puck.buttons = buttons;
        // (an egg covers the view; its buttons must not turn it)
        if !focused || pressed == 0 || self.burrow.show.is_some() {
            return;
        }
        let mods = ctx.input(|i| i.modifiers);
        for bit in 0..32u32 {
            if pressed & (1 << bit) == 0 {
                continue;
            }
            let n = bit + 1;
            self.puck.highest_button = self.puck.highest_button.max(n);
            // The shortcut editor records the button as a key.
            if self.recording_key() {
                self.puck.pressed = Some(n);
                continue;
            }
            let key = button_key(n, mods);
            let hit = self
                .commands
                .iter()
                .find(|c| c.keys.contains(&key))
                .cloned();
            if let Some(c) = hit {
                self.run_command(ctx, &c);
            }
        }
    }

    /// One step of the camera while the cap is off its rest.
    fn puck_step(&mut self, ctx: &egui::Context, focused: bool) {
        if self.now - self.puck.at > STALE_S {
            self.puck.axes = [0.0; 6];
        }
        let moving = focused
            && self.session.has_scene()
            && self.burrow.show.is_none()
            && self.session.spacemouse.shape(self.puck.axes) != [0.0; 6];
        if !moving {
            self.ride_by_puck(None, 0.0);
            self.puck.last_step = None;
            // A rest shorter than the undo step's pause is the same gesture.
            if self.now > self.puck.until {
                self.puck.pivot = None;
            }
            return;
        }
        let dt = self
            .puck
            .last_step
            .map_or(1.0 / 60.0, |t| (self.now - t).clamp(1e-3, 0.1));
        self.puck.last_step = Some(self.now);
        if self.session.riding.is_some() {
            self.ride_by_puck(Some(self.puck.axes), dt);
            ctx.request_repaint();
            return;
        }
        self.puck.until = self.now + PUCK_PAUSE;
        // The gesture is one undo step from its first frame on.
        if !self.session.journal.group_open() {
            self.call("journal.group", json!({ "open": true }));
        }
        // With the cursor choice the turns are about the point under the
        // cursor as the gesture starts, as a mouse orbit, and the centre of
        // the faces shown over empty space; pulls zoom towards the cursor
        // while Zoom to cursor is on, as the wheel.
        let cursor = self.puck_cursor();
        let pivot = match self.puck.pivot {
            Some(p) => p,
            None => {
                let p = self.pivot_at(cursor);
                self.puck.pivot = Some(p);
                p
            }
        };
        let mut input = json!({ "axes": self.puck.axes, "dt_s": dt });
        if let Some(p) = pivot {
            input["pivot"] = json!(p);
        }
        if let Some(c) = cursor.filter(|_| self.session.navigation.zoom_to_cursor) {
            input["cursor_ndc"] = json!(c);
        }
        self.call("view.move6", input);
        ctx.request_repaint();
    }
}

impl MurmelApp {
    /// The pointer over the viewport (nothing in front of it), in
    /// normalised device coordinates, while the turns are about the
    /// cursor.
    fn puck_cursor(&self) -> Option<[f64; 2]> {
        if self.session.spacemouse.pivot != Pivot::Cursor {
            return None;
        }
        let p = self.viewport_hover?;
        let r = self.viewport_rect;
        r.contains(p).then(|| crate::viewport::ndc(p, r))
    }

    /// The status bar's SpaceMouse badge while one is connected; a click
    /// opens its settings.
    pub(crate) fn puck_badge(&mut self, ui: &mut egui::Ui, said: &mut Vec<String>) {
        if self.session.spacemouse_device.is_none() || !self.session.spacemouse.enabled {
            return;
        }
        let text = self.i18n.tr("status-spacemouse");
        let tip = self.i18n.tr("status-spacemouse-tip");
        let b = ui.small_button(&text);
        let name = format!("{text}. {tip}");
        b.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, name.clone())
        });
        let b = self.tip(b, "window.spacemouse");
        if b.clicked() {
            self.spacemouse_open = true;
        }
        said.push(text);
    }

    /// Give button `n` (its plain key) to command `id`, taking it from the
    /// command that had it; `None` leaves the button without a command.
    /// Through settings.set_keys, as the Shortcuts window.
    pub(crate) fn bind_button(&mut self, n: u32, id: Option<&str>) {
        let key = format!("SpaceMouse{n}");
        match id {
            Some(id) => {
                let mut keys = self.keys_of(id);
                if !keys.contains(&key) {
                    keys.push(key);
                }
                // The row showed which command had it: moving it is the
                // choice made, not a clash to warn about.
                self.set_command_keys(id, keys, true);
            }
            None => {
                let holders: Vec<String> =
                    murmel_tools::commands::holders(&self.commands, &key, "")
                        .iter()
                        .map(|c| c.id.clone())
                        .collect();
                for h in holders {
                    let keys: Vec<String> =
                        self.keys_of(&h).into_iter().filter(|k| *k != key).collect();
                    self.set_command_keys(&h, keys, false);
                }
            }
        }
    }

    /// Set one value of the SpaceMouse settings.
    fn set_puck(&mut self, input: serde_json::Value) {
        self.call("settings.set_spacemouse", input);
    }

    /// The SpaceMouse window (Settings ▸ SpaceMouse settings…): the
    /// device, the motion and its speeds, the six axes with their live
    /// value, and the buttons' commands.
    pub(crate) fn spacemouse_window(&mut self, ctx: &egui::Context) {
        if !self.spacemouse_open {
            return;
        }
        let mut open = true;
        let title = self.i18n.tr("spacemouse-title");
        egui::Window::new(title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| self.spacemouse_body(ui));
        self.spacemouse_open &= open;
    }

    fn spacemouse_body(&mut self, ui: &mut egui::Ui) {
        use murmel_engine::spacemouse::{AXES, DEAD_ZONE_MAX, Mode, SPEED_MAX, SPEED_MIN};
        let mut changes: Vec<serde_json::Value> = Vec::new();
        let mut rebind: Vec<(u32, Option<String>)> = Vec::new();
        let mut edit = false;
        let tr = |k: &str| self.i18n.tr(k);
        let device = match &self.session.spacemouse_device {
            Some((source, name)) => self.i18n.tr_args(
                "spacemouse-device",
                &[
                    (
                        "name",
                        if name.is_empty() {
                            tr("status-spacemouse")
                        } else {
                            name.clone()
                        }
                        .into(),
                    ),
                    ("source", tr(&format!("spacemouse-source-{source}")).into()),
                ],
            ),
            // Connected to the driver (or failing to) without an answer
            // yet: say so, rather than that none is installed.
            None => {
                let link = &self.session.spacemouse_link;
                let waiting =
                    self.session.spacemouse.enabled && self.puck.sources.is_some() && !link.heard;
                match &link.problem {
                    Some(p) if waiting => self
                        .i18n
                        .tr_args("spacemouse-link-problem", &[("problem", p.clone().into())]),
                    None if waiting && link.source.as_deref() == Some("driver") => {
                        self.i18n.tr_args(
                            "spacemouse-link-waiting",
                            &[("attempts", link.attempts.into())],
                        )
                    }
                    _ => tr("spacemouse-none"),
                }
            }
        };
        ui.label(device);
        ui.add_space(6.0);
        let m = self.session.spacemouse.clone();
        let mut enabled = m.enabled;
        let mut reconnect = false;
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut enabled, tr("spacemouse-enabled"))
                .changed()
            {
                changes.push(json!({ "enabled": enabled }));
            }
            let b = ui.add_enabled(m.enabled, egui::Button::new(tr("spacemouse-reconnect")));
            reconnect = self.tip(b, "spacemouse.reconnect").clicked();
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("spacemouse-mode")).strong());
        for mode in [Mode::Object, Mode::Camera] {
            let label = tr(&format!("spacemouse-mode-{}", mode.key()));
            if ui.radio(m.mode == mode, label).clicked() && m.mode != mode {
                changes.push(json!({ "mode": mode }));
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("spacemouse-pivot")).strong());
        for pivot in [Pivot::Cursor, Pivot::Centre] {
            let label = tr(&format!("spacemouse-pivot-{}", pivot.key()));
            if ui.radio(m.pivot == pivot, label).clicked() && m.pivot != pivot {
                changes.push(json!({ "pivot": pivot }));
            }
        }
        ui.add_space(6.0);
        for (key, field, value) in [
            ("spacemouse-speed", "speed", m.speed),
            ("spacemouse-pan-speed", "pan_speed", m.pan_speed),
            ("spacemouse-zoom-speed", "zoom_speed", m.zoom_speed),
            ("spacemouse-turn-speed", "turn_speed", m.turn_speed),
        ] {
            let mut v = value;
            let r = ui.add(
                egui::Slider::new(&mut v, SPEED_MIN..=SPEED_MAX)
                    .logarithmic(true)
                    .max_decimals(2)
                    .text(tr(key)),
            );
            if r.changed() {
                changes.push(json!({ field: v }));
            }
        }
        let mut dz = m.dead_zone;
        if ui
            .add(
                egui::Slider::new(&mut dz, 0.0..=DEAD_ZONE_MAX)
                    .max_decimals(2)
                    .text(tr("spacemouse-dead-zone")),
            )
            .changed()
        {
            changes.push(json!({ "dead_zone": dz }));
        }
        let mut dominant = m.dominant;
        if ui
            .checkbox(&mut dominant, tr("spacemouse-dominant"))
            .changed()
        {
            changes.push(json!({ "dominant": dominant }));
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("spacemouse-axes")).strong());
        let live = self.puck.axes;
        egui::Grid::new("spacemouse-axes")
            .num_columns(5)
            .show(ui, |ui| {
                for (k, (name, axis)) in AXES.iter().zip(m.axes()).enumerate() {
                    let label = tr(&format!("spacemouse-axis-{name}"));
                    ui.label(&label);
                    let v = live[k] as f32;
                    ui.add(
                        egui::ProgressBar::new((v + 1.0) / 2.0)
                            .desired_width(110.0)
                            .text(format!("{v:+.2}")),
                    );
                    let mut sp = axis.speed;
                    let r = ui.add_sized(
                        [110.0, 18.0],
                        egui::Slider::new(&mut sp, SPEED_MIN..=SPEED_MAX)
                            .logarithmic(true)
                            .max_decimals(2),
                    );
                    let n = format!("{label}, {}", tr("spacemouse-axis-speed"));
                    r.widget_info(|| egui::WidgetInfo::slider(true, sp, n.clone()));
                    if r.changed() {
                        changes.push(json!({ "axes": { *name: { "speed": sp } } }));
                    }
                    let mut on = axis.enabled;
                    let r = ui.checkbox(&mut on, tr("spacemouse-axis-on"));
                    let n = format!("{label}, {}", tr("spacemouse-axis-on"));
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, n.clone())
                    });
                    if r.changed() {
                        changes.push(json!({ "axes": { *name: { "enabled": on } } }));
                    }
                    let mut inv = axis.invert;
                    let r = ui.checkbox(&mut inv, tr("spacemouse-axis-invert"));
                    let n = format!("{label}, {}", tr("spacemouse-axis-invert"));
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::CheckBox, true, inv, n.clone())
                    });
                    if r.changed() {
                        changes.push(json!({ "axes": { *name: { "invert": inv } } }));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("spacemouse-buttons")).strong());
        // A command for each button (its plain key, SpaceMouse<n>); keys
        // with modifiers are set in the Shortcuts window and listed below.
        let mut plain: Vec<(u32, String)> = Vec::new();
        let mut combos: Vec<(u32, String, String)> = Vec::new();
        for c in &self.commands {
            for k in &c.keys {
                let last = k.rsplit('+').next().unwrap_or("");
                if let Some(n) = murmel_engine::keys::spacemouse_button(last) {
                    if k.as_str() == last {
                        plain.push((n, c.id.clone()));
                    } else {
                        combos.push((n, crate::commands::key_text(k), tr(&c.label_key)));
                    }
                }
            }
        }
        let highest = plain
            .iter()
            .map(|(n, _)| *n)
            .chain(combos.iter().map(|(n, _, _)| *n))
            .chain([2, self.puck.highest_button])
            .max()
            .unwrap_or(2);
        let mut choices: Vec<(String, String)> = self
            .commands
            .iter()
            .map(|c| (tr(&c.label_key), c.id.clone()))
            .collect();
        choices.sort();
        let none = tr("spacemouse-button-none");
        for n in 1..=highest {
            let current = plain
                .iter()
                .find(|(b, _)| *b == n)
                .map(|(_, id)| id.clone());
            let shown = current
                .as_ref()
                .and_then(|id| choices.iter().find(|(_, c)| c == id))
                .map_or(none.clone(), |(l, _)| l.clone());
            let label = match n {
                1 => tr("spacemouse-button-left"),
                2 => tr("spacemouse-button-right"),
                _ => self.i18n.tr_args("spacemouse-button", &[("n", n.into())]),
            };
            egui::ComboBox::new(("spacemouse-button", n), label)
                .selected_text(shown)
                .width(220.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), &none).clicked() && current.is_some()
                    {
                        rebind.push((n, None));
                    }
                    for (l, id) in &choices {
                        let on = current.as_deref() == Some(id.as_str());
                        if ui.selectable_label(on, l).clicked() && !on {
                            rebind.push((n, Some(id.clone())));
                        }
                    }
                });
        }
        combos.sort();
        for (_, key, label) in combos {
            ui.label(format!("{key}: {label}"));
        }
        ui.horizontal(|ui| {
            if ui.button(tr("spacemouse-edit-buttons")).clicked() {
                edit = true;
            }
            if ui.button(tr("spacemouse-reset")).clicked() {
                changes.push(json!({ "reset": true }));
            }
        });
        for c in changes {
            self.set_puck(c);
        }
        if reconnect {
            self.call("spacemouse.reconnect", json!({}));
        }
        for (n, id) in rebind {
            self.bind_button(n, id.as_deref());
        }
        if edit {
            self.open_bindings(crate::shortcuts::Tab::Keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use murmel_input::{Event, Source};

    use crate::app::MurmelApp;

    fn harness() -> Harness<'static, MurmelApp> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1200.0, 800.0))
            .build_eframe(|cc| {
                let mut app = MurmelApp::new(cc, None).unwrap();
                app.session.config_dir = None;
                app.bridge_path = None;
                // No device threads in a test: events are sent by hand.
                app.session.spacemouse = Default::default();
                app.session.spacemouse.enabled = false;
                app.open_path(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../test-fixtures/channel/foehncraft.vtu"),
                );
                app
            });
        h.run_steps(3);
        h
    }

    fn send(h: &mut Harness<'static, MurmelApp>, raw: [i16; 6], buttons: u32) {
        let ctx = h.ctx.clone();
        h.state_mut().puck_event(
            &ctx,
            Event::State {
                source: Source::Hid,
                raw,
                buttons,
            },
            true,
        );
    }

    /// Invariant: in the window, a cap held to the right moves the model
    /// right frame after frame, the whole gesture is one undo step, and
    /// the right side button runs Fit view (its key SpaceMouse2). Breaks
    /// if the window stops calling view.move6 each frame, the gesture
    /// stops grouping its steps (Undo would take one frame back), or
    /// buttons stop reaching the command table.
    #[test]
    fn puck_moves_the_model_in_one_undo_step_and_buttons_run_commands() {
        let mut h = harness();
        assert!(h.state().session.mesh.is_some());
        let steps0 = h.state().session.journal.undo.len();
        let right = h.state().session.camera.basis().0.to_array();
        let t0 = h.state().session.camera.target;
        // Slide right: HID +x.
        send(&mut h, [300, 0, 0, 0, 0, 0], 0);
        h.run_steps(10);
        let t1 = h.state().session.camera.target;
        let along = (0..3).map(|k| (t1[k] - t0[k]) * right[k]).sum::<f64>();
        assert!(along < 0.0, "the model went right: {along}");
        send(&mut h, [0; 6], 0);
        // Past the pause, so the gesture's step closes.
        for _ in 0..40 {
            h.step();
        }
        assert_eq!(h.state().session.journal.undo.len(), steps0 + 1);
        // Zoom in, then the right button fits the view again.
        h.state_mut()
            .call("view.zoom", serde_json::json!({"factor": 0.2}));
        let near = h.state().session.camera.distance;
        send(&mut h, [0; 6], 0b10);
        send(&mut h, [0; 6], 0);
        h.run_steps(30);
        assert!(h.state().session.camera.distance > near * 2.0);
    }

    /// Invariant: the cap moves whatever is shown, with no mesh open: a
    /// porous structure alone slides and turns about its middle. Breaks
    /// when the window waits for a mesh again: the cap then did nothing
    /// until one was loaded, which looked like a lost connection (the
    /// Mac test of 2026-12-23). The other tests here open a mesh.
    #[test]
    fn puck_moves_a_porous_structure_without_a_mesh() {
        let mut h = harness();
        h.state_mut().call("mesh.close", serde_json::json!({}));
        h.state_mut()
            .call("porous.new", serde_json::json!({"family": "tpms"}));
        h.run_steps(3);
        assert!(h.state().session.mesh.is_none());
        let centre = h.state().session.scene_bounds().center();
        assert_eq!(h.state_mut().pivot_at(None), Some(centre));
        let (t0, yaw0) = {
            let c = &h.state().session.camera;
            (c.target, c.yaw_deg)
        };
        // Slide right (HID +x), then twist (raw axis 5).
        send(&mut h, [300, 0, 0, 0, 0, 0], 0);
        h.run_steps(5);
        assert_ne!(h.state().session.camera.target, t0, "it slides");
        send(&mut h, [0, 0, 0, 0, 0, 300], 0);
        h.run_steps(5);
        assert_ne!(h.state().session.camera.yaw_deg, yaw0, "it turns");
    }

    /// Invariant: with the pointer over the model, a gesture turns about
    /// the point under it, picked once as the gesture starts and kept to
    /// its end (as a mouse orbit), and with the turn point set to centre it
    /// turns about the centre of what is shown. Breaks if the window stops
    /// passing the cursor's point, re-picks it every frame (the model
    /// would slide under a still cursor), or ignores the setting.
    #[test]
    fn puck_turns_about_the_point_under_the_cursor() {
        let mut h = harness();
        let r = h.state().viewport_rect;
        let at = r.center() + egui::vec2(60.0, 25.0);
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(2);
        let ndc = crate::viewport::ndc(at, r);
        let under = h.state_mut().pivot_at(Some(ndc)).unwrap();
        let centre = h.state_mut().pivot_at(None).unwrap();
        assert!(
            (0..3).any(|k| (under[k] - centre[k]).abs() > 1e-6),
            "the point under the cursor is not the centre"
        );
        // Twist: HID raw axis 5 is ry.
        send(&mut h, [0, 0, 0, 0, 0, 300], 0);
        // A few frames (the harness steps a quarter second, and a state
        // older than two seconds is taken as rest).
        h.run_steps(5);
        assert_eq!(h.state().puck.pivot, Some(Some(under)));
        send(&mut h, [0; 6], 0);
        for _ in 0..40 {
            h.step();
        }
        assert_eq!(h.state().puck.pivot, None, "the gesture ended");
        h.state_mut().session.spacemouse.pivot = super::Pivot::Centre;
        let centre = h.state_mut().pivot_at(None).unwrap();
        send(&mut h, [0, 0, 0, 0, 0, 300], 0);
        h.run_steps(3);
        assert_eq!(h.state().puck.pivot, Some(Some(centre)));
    }
}
