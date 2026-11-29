//! `murmelcraft --spacemouse-probe`: the guided SpaceMouse probe in a
//! small window of its own. The 3Dconnexion driver sends motion only to
//! the program in front, so on a Mac with the driver this is where the
//! driver route is checked (`murmel spacemouse probe` runs in a terminal,
//! which is in front instead). The report is printed on stdout too.

use std::time::Instant;

use egui::{RichText, Ui};
use murmel_engine::Tokens;
use murmel_input::probe::{Phase, Probe};
use murmel_input::sources::{self, Sources, Which};
use murmel_input::{Event, Map, Raw, Source, Wake};

use crate::i18n::I18n;
use crate::style;

pub struct ProbeApp {
    i18n: I18n,
    sources: Sources,
    probe: Option<Probe>,
    t0: Instant,
    /// The last state of each source.
    last: Vec<(Source, Raw, u32)>,
    /// What each source said (started, connected, problems): lines of the
    /// report, which is sent back as it is, so in English.
    status: Vec<String>,
    printed: bool,
    copied: bool,
}

/// The name the driver should know this program by: its executable's.
fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "murmelcraft".into())
}

impl ProbeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        let tokens = Tokens::builtin()?;
        style::install(&cc.egui_ctx, &tokens);
        let ctx = cc.egui_ctx.clone();
        let wake = move || -> Option<Wake> {
            let c = ctx.clone();
            Some(Box::new(move || c.request_repaint()))
        };
        let name = app_name();
        let sources = sources::start(Which::Both, &name, &wake);
        let status = sources
            .started
            .iter()
            .map(|(s, r)| match r {
                Ok(()) if *s == Source::Driver => format!("driver: registered as \"{name}\""),
                Ok(()) => format!("{}: started", s.key()),
                Err(e) => format!("{}: {e}", s.key()),
            })
            .collect();
        Ok(Self {
            i18n: I18n::english()?,
            sources,
            probe: None,
            t0: Instant::now(),
            last: Vec::new(),
            status,
            printed: false,
            copied: false,
        })
    }

    fn take_events(&mut self) {
        while let Ok(e) = self.sources.rx.try_recv() {
            match e {
                Event::Connected { source, name } => {
                    self.status
                        .push(format!("{}: connected {name}", source.key()));
                }
                Event::Disconnected { source } => {
                    self.status.push(format!("{}: device gone", source.key()));
                }
                Event::Problem { source, text } => {
                    self.status.push(format!("{}: {text}", source.key()));
                }
                Event::State {
                    source,
                    raw,
                    buttons,
                } => {
                    match self.last.iter_mut().find(|l| l.0 == source) {
                        Some(l) => *l = (source, raw, buttons),
                        None => self.last.push((source, raw, buttons)),
                    }
                    let p = self.probe.get_or_insert_with(|| Probe::new(source));
                    if p.source == source {
                        p.feed(&raw, buttons, self.t0.elapsed().as_secs_f64());
                    }
                }
            }
        }
    }

    /// The report as sent back: version, platform, states per source and
    /// the probe's measurements.
    fn report(&self) -> String {
        let mut r = format!(
            "murmelcraft {}  {}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        for s in &self.status {
            r += &format!("{s}\n");
        }
        if let Some(p) = &self.probe {
            r += &p.report();
        }
        r
    }

    fn body(&mut self, ui: &mut Ui) {
        let tr = |k: &str| self.i18n.tr(k);
        ui.heading(tr("spacemouse-probe-title"));
        ui.label(tr("spacemouse-probe-intro"));
        ui.add_space(12.0);
        let prompt = match &self.probe {
            None => tr("spacemouse-probe-waiting"),
            Some(p) => tr(&format!("spacemouse-probe-{}", p.phase.key())),
        };
        ui.label(RichText::new(prompt).size(20.0).strong());
        if let Some(p) = &mut self.probe
            && matches!(p.phase, Phase::Button(_) | Phase::ButtonUp(_))
            && ui.button(self.i18n.tr("spacemouse-probe-skip")).clicked()
        {
            p.skip();
        }
        ui.add_space(12.0);
        ui.label(RichText::new(self.i18n.tr("spacemouse-probe-axes")).strong());
        let names = ["tx", "ty", "tz", "rx", "ry", "rz"];
        for (source, raw, buttons) in &self.last {
            let a = Map::of(*source).apply(raw);
            ui.label(format!("{}  buttons {buttons:#x}", source.key()));
            for (n, v) in names.iter().zip(a.iter()) {
                ui.add(
                    egui::ProgressBar::new((v + 1.0) / 2.0)
                        .desired_width(320.0)
                        .text(format!("{n} {v:+.2}")),
                );
            }
        }
        ui.add_space(12.0);
        ui.label(RichText::new(self.i18n.tr("spacemouse-probe-sources")).strong());
        for s in &self.status {
            ui.label(s);
        }
        if self.probe.as_ref().is_some_and(|p| p.phase == Phase::Done) {
            let report = self.report();
            if !self.printed {
                println!("{report}");
                self.printed = true;
            }
            ui.add_space(12.0);
            ui.label(RichText::new(self.i18n.tr("spacemouse-probe-report")).strong());
            ui.label(RichText::new(&report).monospace());
            let label = if self.copied {
                "spacemouse-probe-copied"
            } else {
                "spacemouse-probe-copy"
            };
            if ui.button(self.i18n.tr(label)).clicked() {
                ui.ctx().copy_text(report);
                self.copied = true;
            }
        }
    }
}

impl eframe::App for ProbeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.take_events();
        // A cap held still sends no new state; the hold still counts.
        if let Some(p) = &mut self.probe
            && let Some((_, raw, buttons)) = self.last.iter().find(|l| l.0 == p.source)
        {
            p.feed(raw, *buttons, self.t0.elapsed().as_secs_f64());
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.body(ui));
        });
        // The hold of a move is timed, so look again while the cap is held.
        if self
            .probe
            .as_ref()
            .is_some_and(|p| matches!(p.phase, Phase::Move(_)))
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use murmel_input::probe::{BUTTONS, MOVES, Phase};

    use crate::i18n::I18n;

    /// Invariant: every prompt the probe can show has its English text
    /// (the keys are built with format!, so the window's key check does
    /// not see them). Breaks if a move or button is added or renamed in
    /// murmel-input without its `spacemouse-probe-<key>` message.
    #[test]
    fn every_probe_prompt_has_its_text() {
        let t = I18n::english().unwrap();
        let mut phases = vec![Phase::Release(0), Phase::ButtonUp(0), Phase::Done];
        phases.extend((0..MOVES.len()).map(Phase::Move));
        phases.extend((0..BUTTONS.len()).map(Phase::Button));
        for p in phases {
            let key = format!("spacemouse-probe-{}", p.key());
            assert!(t.has(&key), "{key}");
        }
    }
}
