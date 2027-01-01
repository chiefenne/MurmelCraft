//! The Run monitor (the maintainer's cards of 2026-12-07): the tables of
//! several FoehnCraft runs ([`crate::runlog`]) plotted against iteration,
//! step or time, compared run by run.
//!
//! - **Stacked plots** share one x axis; each line of a plot sits on the
//!   left or the right y axis, each axis linear or log.
//! - **Runs told apart automatically**: a plot with one quantity colours
//!   each run; a plot with several colours each quantity and dashes each
//!   run; a single run colours its quantities. Every line's hue, dash and
//!   width can be set, by trace or by run.
//! - A trace names a column (and optionally its table); it is drawn for
//!   every run shown that has the column, so a comparison is one trace.
//!   A run without the named table uses its first table with the column.
//!
//! One model feeds every front end: [`View::layout`] places the plots in
//! a rectangle as chart primitives ([`Prim`]) that the window (egui), the
//! PNG export (vello_cpu) and the SVG export draw alike. Lines with more
//! points than pixels keep each pixel column's first, lowest, highest and
//! last point (the M4 reduction of Jugel et al., "M4: a visualization-
//! oriented time series data aggregation", VLDB 2014), so a residual's
//! spikes stay visible.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::chart::{Anchor, Axis, Ink, LABEL_PT, Prim, linear_axis, log_axis};
use crate::i18n::I18n;
use crate::runlog::{RunError, RunLog};

/// The most series hues (`[chart] series` of the tokens), never cycled.
pub const MAX_HUES: usize = crate::chart::MAX_SERIES;
/// The most plots stacked.
pub const MAX_PLOTS: usize = 4;
/// The most runs shown at once: one hue or one dash each.
pub const MAX_RUNS: usize = 6;

/// What the x axis counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum XKind {
    /// The iteration or step of each table.
    #[default]
    Index,
    /// Simulated time (tables without a time column are left out).
    Time,
}

/// The y axis a trace sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

/// A dash pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    Solid,
    Dash,
    Dot,
    DashDot,
    LongDash,
    DashDotDot,
}

impl Dash {
    pub const ALL: [Dash; 6] = [
        Dash::Solid,
        Dash::Dash,
        Dash::Dot,
        Dash::DashDot,
        Dash::LongDash,
        Dash::DashDotDot,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Dash::Solid => "solid",
            Dash::Dash => "dash",
            Dash::Dot => "dot",
            Dash::DashDot => "dash_dot",
            Dash::LongDash => "long_dash",
            Dash::DashDotDot => "dash_dot_dot",
        }
    }

    /// On and off lengths in units of the line width (empty: solid).
    fn pattern(self) -> &'static [f64] {
        match self {
            Dash::Solid => &[],
            Dash::Dash => &[4.0, 3.0],
            Dash::Dot => &[1.0, 2.0],
            Dash::DashDot => &[4.0, 2.0, 1.0, 2.0],
            Dash::LongDash => &[8.0, 3.0],
            Dash::DashDotDot => &[4.0, 2.0, 1.0, 2.0, 1.0, 2.0],
        }
    }
}

/// A line's look; what is left out follows the automatic rule.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct LineStyle {
    /// Series hue 0 to 5 of the tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<Dash>,
    /// Points, 0.5 to 6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
}

/// One quantity of a plot, drawn for every run shown that has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub column: String,
    /// The table (file stem, `log` for flow.log); left out, or a run
    /// without it: the first table of the run that has the column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub style: LineStyle,
}

/// One y axis: log or linear, and a fixed range (left out: the data's).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct AxisSpec {
    #[serde(default)]
    pub log: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// One plot of the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct PlotSpec {
    #[serde(default)]
    pub traces: Vec<Trace>,
    #[serde(default)]
    pub left: AxisSpec,
    #[serde(default)]
    pub right: AxisSpec,
}

/// What the Run monitor shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonitorSpec {
    #[serde(default)]
    pub plots: Vec<PlotSpec>,
    #[serde(default)]
    pub x: XKind,
    #[serde(default)]
    pub x_log: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_max: Option<f64>,
    /// Whether the window follows the runs' files (and their live port).
    #[serde(default = "yes")]
    pub follow: bool,
}

fn yes() -> bool {
    true
}

impl Default for MonitorSpec {
    fn default() -> Self {
        Self {
            plots: Vec::new(),
            x: XKind::Index,
            x_log: false,
            x_min: None,
            x_max: None,
            follow: true,
        }
    }
}

/// A run in the monitor: its tables, look and whether it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub run: RunLog,
    pub style: LineStyle,
    pub hidden: bool,
}

/// The runs of a session and what the Run monitor shows.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Monitor {
    pub runs: Vec<Shown>,
    pub spec: MonitorSpec,
    next: usize,
}

/// A line placed in a plot.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewLine {
    /// The legend's text.
    pub name: String,
    pub run: String,
    pub column: String,
    pub table: String,
    pub unit: String,
    pub side: Side,
    pub hue: usize,
    pub dash: Dash,
    pub width: f64,
    /// (x, y): x in the table's unit, y in `unit`.
    pub points: Vec<[f64; 2]>,
    /// How y came from the table's values.
    #[serde(skip)]
    pub values: crate::shown_units::Shown,
}

/// A plot placed: its axes (none for a side without lines) and lines.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewPlot {
    pub left: Option<Axis>,
    pub right: Option<Axis>,
    pub lines: Vec<ViewLine>,
}

/// What the monitor draws: the plots, the shared x axis, notes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub title: String,
    pub x: Axis,
    pub plots: Vec<ViewPlot>,
    pub notes: Vec<String>,
}

/// Primitives and where each plot's frame lies (x0, y0, x1, y1 points).
pub struct Laid {
    pub prims: Vec<Prim>,
    pub frames: Vec<[f64; 4]>,
}

impl Monitor {
    /// Open a run and add it; a first run gets the default plots.
    /// Any file of a run opens the whole run; each solve of its record
    /// (the levels of a grid study) is a run of its own (the maintainer's
    /// cards of 2026-12-08). The first run of the folder is returned.
    pub fn open(&mut self, path: &std::path::Path) -> Result<&Shown, RunError> {
        let folder = RunLog::folder_of(path);
        if let Some(k) = self.runs.iter().position(|s| s.run.folder == folder) {
            return Ok(&self.runs[k]);
        }
        self.next += 1;
        let run = RunLog::open(path, format!("r{}", self.next))?;
        let solves = run.solves();
        let first = self.runs.is_empty();
        let at = self.runs.len();
        self.add(run);
        for k in 1..solves {
            self.next += 1;
            let r = RunLog::open_solve(path, format!("r{}", self.next), k)?;
            self.add(r);
        }
        if first && self.spec.plots.is_empty() {
            self.spec = default_spec(&self.runs[0].run);
        }
        Ok(&self.runs[at])
    }

    fn add(&mut self, run: RunLog) {
        self.runs.push(Shown {
            run,
            style: LineStyle::default(),
            hidden: self.runs.iter().filter(|s| !s.hidden).count() >= MAX_RUNS,
        });
    }

    /// The run with id or label `name`.
    pub fn run_index(&self, name: &str) -> Option<usize> {
        self.runs
            .iter()
            .position(|s| s.run.id == name)
            .or_else(|| self.runs.iter().position(|s| s.run.label == name))
    }

    /// Read what every run appended; the number of new rows.
    /// A record that began its next solve while followed adds that solve
    /// as a run.
    pub fn refresh(&mut self) -> usize {
        let mut n: usize = self.runs.iter_mut().map(|s| s.run.refresh()).sum();
        let mut more = Vec::new();
        for s in &self.runs {
            let seen = self
                .runs
                .iter()
                .filter(|o| o.run.folder == s.run.folder)
                .map(|o| o.run.solve() + 1)
                .max()
                .unwrap_or(1);
            if s.run.jsonl.is_some()
                && s.run.solves() > seen
                && !more
                    .iter()
                    .any(|(f, _): &(std::path::PathBuf, usize)| *f == s.run.folder)
            {
                more.push((s.run.folder.clone(), seen));
            }
        }
        for (folder, from) in more {
            let total = self
                .runs
                .iter()
                .filter(|o| o.run.folder == folder)
                .map(|o| o.run.solves())
                .max()
                .unwrap_or(1);
            for k in from..total {
                self.next += 1;
                if let Ok(r) = RunLog::open_solve(&folder, format!("r{}", self.next), k) {
                    n += r.tables.iter().map(|t| t.rows.len()).sum::<usize>();
                    self.add(r);
                }
            }
        }
        n
    }

    pub fn summary(&self) -> Value {
        json!({
            "runs": self.runs.iter().map(|s| {
                let mut v = s.run.summary();
                v["style"] = json!(s.style);
                v["hidden"] = json!(s.hidden);
                v
            }).collect::<Vec<_>>(),
            "spec": self.spec,
        })
    }

    /// Check a spec against the runs: plots, traces per plot, columns
    /// that no run has, hues and widths.
    pub fn check(&self, spec: &MonitorSpec) -> Result<(), String> {
        if spec.plots.len() > MAX_PLOTS {
            return Err(format!(
                "{} plots; the monitor stacks at most {MAX_PLOTS}",
                spec.plots.len()
            ));
        }
        for (k, p) in spec.plots.iter().enumerate() {
            if p.traces.len() > MAX_HUES {
                return Err(format!(
                    "plot {} has {} traces; at most {MAX_HUES} (one hue each, never repeated)",
                    k + 1,
                    p.traces.len()
                ));
            }
            for t in &p.traces {
                if !self
                    .runs
                    .iter()
                    .any(|s| s.run.find(&t.column, t.table.as_deref()).is_some())
                {
                    let mut have: Vec<String> = self
                        .runs
                        .iter()
                        .flat_map(|s| s.run.tables.iter())
                        .flat_map(|t| t.columns.iter().map(|c| c.name.clone()))
                        .collect();
                    have.sort();
                    have.dedup();
                    return Err(format!(
                        "no run has the column {}{}; columns: {}",
                        t.column,
                        t.table
                            .as_ref()
                            .map(|n| format!(" in table {n}"))
                            .unwrap_or_default(),
                        have.join(", ")
                    ));
                }
                check_style(&t.style)?;
            }
            for a in [p.left, p.right] {
                if let (Some(lo), Some(hi)) = (a.min, a.max)
                    && lo >= hi
                {
                    return Err(format!("an axis from {lo} to {hi} is empty"));
                }
                if a.log && a.min.is_some_and(|v| v <= 0.0) {
                    return Err("a log axis starts above zero".into());
                }
            }
        }
        if let (Some(lo), Some(hi)) = (spec.x_min, spec.x_max)
            && lo >= hi
        {
            return Err(format!("the x axis from {lo} to {hi} is empty"));
        }
        Ok(())
    }

    /// Place what the spec shows, in `units` (`None`: as in the tables,
    /// for data).
    pub fn view(&self, i18n: &I18n, units: Option<&crate::shown_units::Units>) -> View {
        let shown: Vec<&Shown> = self.runs.iter().filter(|s| !s.hidden).collect();
        let mut notes = Vec::new();
        let mut plots = Vec::new();
        let (mut xlo, mut xhi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut x_title = String::new();
        for p in &self.spec.plots {
            let mut lines = Vec::new();
            let nt = p.traces.len();
            let nr = shown.len();
            for (r, s) in shown.iter().enumerate() {
                for (k, t) in p.traces.iter().enumerate() {
                    // A run without the trace's table (a steady residuals.csv
                    // beside a transient record's history) draws the column
                    // from its first table that has it.
                    let Some((table, c)) = s
                        .run
                        .find(&t.column, t.table.as_deref())
                        .or_else(|| s.run.find(&t.column, None))
                    else {
                        continue;
                    };
                    let xc = match self.spec.x {
                        XKind::Index => Some(table.index_column()),
                        XKind::Time => table.time_column(),
                    };
                    let Some(xc) = xc else {
                        notes.push(i18n.tr_args(
                            "runs-note-no-time",
                            &[
                                ("table", table.name.clone().into()),
                                ("run", s.run.label.clone().into()),
                            ],
                        ));
                        continue;
                    };
                    if x_title.is_empty() {
                        x_title = match self.spec.x {
                            XKind::Index => table.columns[xc].name.clone(),
                            XKind::Time => i18n.tr("runs-x-time"),
                        };
                    }
                    let mut pts = table.points(xc, c);
                    let column = &table.columns[c];
                    let unit = Some(column.unit.as_str()).filter(|u| !u.is_empty());
                    let values =
                        units.map_or_else(Default::default, |u| u.show(&column.name, unit));
                    for q in &mut pts {
                        q[1] = values.to(q[1]);
                    }
                    let log = match t.side {
                        Side::Left => p.left.log,
                        Side::Right => p.right.log,
                    };
                    if log {
                        let before = pts.len();
                        pts.retain(|q| q[1] > 0.0);
                        if pts.len() < before {
                            notes.push(
                                i18n.tr_args(
                                    "runs-note-log",
                                    &[("column", t.column.clone().into())],
                                ),
                            );
                        }
                    }
                    if self.spec.x_log {
                        pts.retain(|q| q[0] > 0.0);
                    }
                    for q in &pts {
                        xlo = xlo.min(q[0]);
                        xhi = xhi.max(q[0]);
                    }
                    // The automatic rule, then the trace's and the run's own.
                    let by_run = nt == 1 && nr > 1;
                    let (auto_hue, auto_dash) = if nr == 1 {
                        (k, Dash::Solid)
                    } else if nt == 1 {
                        (r, Dash::Solid)
                    } else {
                        (k, Dash::ALL[r % Dash::ALL.len()])
                    };
                    let hue = if by_run {
                        s.style.hue.or(t.style.hue)
                    } else {
                        t.style.hue.or(s.style.hue)
                    }
                    .unwrap_or(auto_hue)
                    .min(MAX_HUES - 1);
                    let dash = if nt > 1 && nr > 1 {
                        s.style.dash.or(t.style.dash)
                    } else {
                        t.style.dash.or(s.style.dash)
                    }
                    .unwrap_or(auto_dash);
                    let width = t.style.width.or(s.style.width).unwrap_or(1.5);
                    let label = table.columns[c].name.clone();
                    let name = match (nr > 1, nt > 1) {
                        (true, true) => format!("{} · {label}", s.run.label),
                        (true, false) => s.run.label.clone(),
                        _ => label,
                    };
                    lines.push(ViewLine {
                        name,
                        run: s.run.id.clone(),
                        column: t.column.clone(),
                        table: table.name.clone(),
                        unit: values.unit.clone().unwrap_or_else(|| column.unit.clone()),
                        values,
                        side: t.side,
                        hue,
                        dash,
                        width,
                        points: pts,
                    });
                }
            }
            plots.push(lines);
        }
        if let Some(v) = self.spec.x_min {
            xlo = v;
        }
        if let Some(v) = self.spec.x_max {
            xhi = v;
        }
        if !xlo.is_finite() || !xhi.is_finite() {
            (xlo, xhi) = (0.0, 1.0);
        }
        let x_unit = if self.spec.x == XKind::Time { "s" } else { "-" };
        let x = if self.spec.x_log && xlo > 0.0 {
            log_axis(x_title, x_unit, xlo, xhi.max(xlo * 10.0))
        } else {
            let mut a = linear_axis(x_title, x_unit, xlo, xhi, 8);
            // An index axis starts and ends at the data, not at nice ticks.
            if self.spec.x == XKind::Index || self.spec.x_min.is_some() || self.spec.x_max.is_some()
            {
                a.min = xlo;
                a.max = if xhi > xlo { xhi } else { xlo + 1.0 };
                a.ticks.retain(|t| *t >= a.min && *t <= a.max);
            }
            a
        };
        let plots = self
            .spec
            .plots
            .iter()
            .zip(plots)
            .map(|(p, lines)| ViewPlot {
                left: side_axis(&lines, Side::Left, &p.left, &x),
                right: side_axis(&lines, Side::Right, &p.right, &x),
                lines,
            })
            .collect();
        notes.sort();
        notes.dedup();
        View {
            title: i18n.tr("runs-title"),
            x,
            plots,
            notes,
        }
    }
}

fn check_style(s: &LineStyle) -> Result<(), String> {
    if s.hue.is_some_and(|h| h >= MAX_HUES) {
        return Err(format!(
            "hue {} is outside 0 to {}",
            s.hue.unwrap_or(0),
            MAX_HUES - 1
        ));
    }
    if s.width.is_some_and(|w| !(0.5..=6.0).contains(&w)) {
        return Err(format!(
            "width {} is outside 0.5 to 6",
            s.width.unwrap_or(0.0)
        ));
    }
    Ok(())
}

/// Check a run's own look.
pub fn check_run_style(s: &LineStyle) -> Result<(), String> {
    check_style(s)
}

/// The axis of one side over the lines on it within the x range.
fn side_axis(lines: &[ViewLine], side: Side, spec: &AxisSpec, x: &Axis) -> Option<Axis> {
    let on: Vec<&ViewLine> = lines.iter().filter(|l| l.side == side).collect();
    if on.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in &on {
        for q in &l.points {
            if q[0] >= x.min && q[0] <= x.max {
                lo = lo.min(q[1]);
                hi = hi.max(q[1]);
            }
        }
    }
    // The limits are given in the table's unit.
    if let Some(v) = spec.min {
        lo = on[0].values.to(v);
    }
    if let Some(v) = spec.max {
        hi = on[0].values.to(v);
    }
    let mut units: Vec<&str> = on.iter().map(|l| l.unit.as_str()).collect();
    units.sort();
    units.dedup();
    let unit = if units.len() == 1 { units[0] } else { "" };
    let mut names: Vec<&str> = on.iter().map(|l| l.column.as_str()).collect();
    names.dedup();
    let mut uniq = Vec::new();
    for n in names {
        if !uniq.contains(&n) {
            uniq.push(n);
        }
    }
    let title = if uniq.len() <= 3 {
        uniq.join(", ")
    } else {
        format!("{}, …", uniq[..3].join(", "))
    };
    if spec.log {
        if lo.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) || !hi.is_finite() {
            (lo, hi) = (1e-6, 1.0);
        }
        let mut a = log_axis(title, unit, lo, hi.max(lo * 10.0));
        if spec.min.is_some() || spec.max.is_some() {
            a.min = lo;
            a.max = hi;
            a.ticks.retain(|t| *t >= lo && *t <= hi);
        }
        Some(a)
    } else {
        if !lo.is_finite() || !hi.is_finite() {
            (lo, hi) = (0.0, 1.0);
        }
        let mut a = linear_axis(title, unit, lo, hi, 6);
        if spec.min.is_some() || spec.max.is_some() {
            a.min = lo;
            a.max = hi;
            a.ticks.retain(|t| *t >= lo && *t <= hi);
        }
        Some(a)
    }
}

/// The plots a first run gets: its residuals on a log axis, and below
/// its monitors (or, without them, its forces or history) on a linear one.
pub fn default_spec(run: &RunLog) -> MonitorSpec {
    let mut plots = Vec::new();
    let pick = |want: &dyn Fn(&crate::runlog::Column, &str) -> bool| -> Vec<Trace> {
        let mut out: Vec<Trace> = Vec::new();
        for t in &run.tables {
            for c in &t.columns {
                if out.len() < MAX_HUES
                    && want(c, &t.name)
                    && !out.iter().any(|o| o.column == c.name)
                {
                    out.push(Trace {
                        column: c.name.clone(),
                        table: Some(t.name.clone()),
                        side: Side::Left,
                        style: LineStyle::default(),
                    });
                }
            }
            if !out.is_empty() {
                break;
            }
        }
        out
    };
    let res = pick(&|c, _| c.group == "residual");
    if !res.is_empty() {
        plots.push(PlotSpec {
            traces: res,
            left: AxisSpec {
                log: true,
                ..AxisSpec::default()
            },
            right: AxisSpec::default(),
        });
    }
    let mon = pick(&|c, t| t.starts_with("monitors") && c.role == crate::runlog::Role::Value);
    if !mon.is_empty() {
        plots.push(PlotSpec {
            traces: mon,
            ..PlotSpec::default()
        });
    }
    if plots.is_empty()
        && let Some(t) = run.tables.first()
    {
        let traces: Vec<Trace> = t
            .columns
            .iter()
            .filter(|c| c.role == crate::runlog::Role::Value)
            .take(MAX_HUES)
            .map(|c| Trace {
                column: c.name.clone(),
                table: Some(t.name.clone()),
                side: Side::Left,
                style: LineStyle::default(),
            })
            .collect();
        plots.push(PlotSpec {
            traces,
            ..PlotSpec::default()
        });
    }
    MonitorSpec {
        plots,
        ..MonitorSpec::default()
    }
}

// ----------------------------------------------------------- layout

/// Cut a polyline into its dashes, `pattern` in points.
fn dashed(points: &[[f64; 2]], pattern: &[f64]) -> Vec<Vec<[f64; 2]>> {
    if pattern.is_empty() || points.len() < 2 {
        return vec![points.to_vec()];
    }
    let mut out = Vec::new();
    let mut cur: Vec<[f64; 2]> = vec![points[0]];
    let (mut k, mut left, mut on) = (0usize, pattern[0], true);
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let mut done = 0.0;
        while len - done > left {
            done += left;
            let t = done / len;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if on {
                cur.push(p);
                out.push(std::mem::take(&mut cur));
            } else {
                cur = vec![p];
            }
            on = !on;
            k = (k + 1) % pattern.len();
            left = pattern[k];
        }
        left -= len - done;
        if on {
            cur.push(b);
        }
    }
    if on && cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Keep each pixel column's first, lowest, highest and last point (M4).
fn m4(points: &[[f64; 2]], columns: usize) -> Vec<[f64; 2]> {
    if points.len() <= columns * 4 || columns == 0 {
        return points.to_vec();
    }
    let (x0, x1) = (points[0][0], points[points.len() - 1][0]);
    if x1 <= x0 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(columns * 4);
    let mut start = 0;
    while start < points.len() {
        let col = (((points[start][0] - x0) / (x1 - x0)) * columns as f64).floor();
        let mut end = start + 1;
        while end < points.len()
            && (((points[end][0] - x0) / (x1 - x0)) * columns as f64).floor() == col
        {
            end += 1;
        }
        let s = &points[start..end];
        let (mut lo, mut hi) = (0, 0);
        for (k, q) in s.iter().enumerate() {
            if q[1] < s[lo][1] {
                lo = k;
            }
            if q[1] > s[hi][1] {
                hi = k;
            }
        }
        let mut idx = vec![0, lo, hi, s.len() - 1];
        idx.sort_unstable();
        idx.dedup();
        out.extend(idx.into_iter().map(|k| s[k]));
        start = end;
    }
    out
}

impl View {
    /// Place the stacked plots in a `w` × `h` rectangle (points): per plot
    /// a legend row, the left axis' title left and the right one's right,
    /// tick labels outside the frame; the x tick labels and title under
    /// the last plot only.
    pub fn layout(
        &self,
        w: f64,
        h: f64,
        background: bool,
        measure: &dyn Fn(&str, f64) -> f64,
    ) -> Laid {
        let mut out = Vec::new();
        let mut frames = Vec::new();
        if background {
            out.push(Prim::Rect {
                rect: [0.0, 0.0, w, h],
                ink: Ink::Background,
            });
        }
        let n = self.plots.len().max(1);
        let pad = 10.0;
        let bottom = 2.0 * LABEL_PT + 14.0;
        let gap = 8.0;
        let each = (h - pad - bottom - gap * (n as f64 - 1.0)) / n as f64;
        if each < 40.0 {
            return Laid { prims: out, frames };
        }
        // One width for the tick labels of every plot, so the frames line up.
        let labels = |a: &Option<Axis>| -> f64 {
            a.as_ref()
                .map(|a| {
                    a.ticks
                        .iter()
                        .map(|t| measure(&a.tick_label(*t), LABEL_PT))
                        .fold(0.0, f64::max)
                })
                .unwrap_or(0.0)
        };
        let lw = self
            .plots
            .iter()
            .map(|p| labels(&p.left))
            .fold(0.0, f64::max);
        let rw = self
            .plots
            .iter()
            .map(|p| labels(&p.right))
            .fold(0.0, f64::max);
        let x0 = pad + lw + 6.0;
        let x1 = w - pad - if rw > 0.0 { rw + 6.0 } else { 6.0 };
        if x1 - x0 < 40.0 {
            return Laid { prims: out, frames };
        }
        let px = |v: f64| x0 + (x1 - x0) * self.x.position(v);
        for (k, p) in self.plots.iter().enumerate() {
            let top = pad + k as f64 * (each + gap);
            // The legend, wrapped to the width.
            let mut y = top + LABEL_PT;
            let mut x = x0;
            let row = LABEL_PT + 5.0;
            for l in &p.lines {
                let tw = measure(&l.name, LABEL_PT) + 24.0 + 12.0;
                if x + tw > x1 && x > x0 {
                    x = x0;
                    y += row;
                }
                let sw = dashed(
                    &[[x, y - 4.0], [x + 20.0, y - 4.0]],
                    &scaled(l.dash, l.width),
                );
                for seg in sw {
                    out.push(Prim::Polyline {
                        points: seg,
                        width: l.width.max(1.5),
                        ink: Ink::Series(l.hue),
                    });
                }
                out.push(Prim::Text {
                    text: l.name.clone(),
                    at: [x + 24.0, y],
                    size: LABEL_PT,
                    anchor: Anchor::Start,
                    ink: Ink::TextSecondary,
                });
                x += tw;
            }
            // The axes' titles.
            y += row;
            if let Some(a) = &p.left {
                out.push(Prim::Text {
                    text: a.title_with_unit(),
                    at: [pad, y],
                    size: LABEL_PT,
                    anchor: Anchor::Start,
                    ink: Ink::TextSecondary,
                });
            }
            if let Some(a) = &p.right {
                out.push(Prim::Text {
                    text: a.title_with_unit(),
                    at: [w - pad, y],
                    size: LABEL_PT,
                    anchor: Anchor::End,
                    ink: Ink::TextSecondary,
                });
            }
            let fy0 = y + 8.0;
            let fy1 = top + each;
            if fy1 - fy0 < 20.0 {
                continue;
            }
            frames.push([x0, fy0, x1, fy1]);
            // Grid of the left axis (else the right), tick labels both sides.
            for (a, left) in [(&p.left, true), (&p.right, false)] {
                let Some(a) = a else { continue };
                let py = |v: f64| fy1 - (fy1 - fy0) * a.position(v);
                for t in &a.ticks {
                    let yy = py(*t);
                    if left || p.left.is_none() {
                        out.push(Prim::Polyline {
                            points: vec![[x0, yy], [x1, yy]],
                            width: 0.5,
                            ink: Ink::Grid,
                        });
                    }
                    out.push(Prim::Text {
                        text: a.tick_label(*t),
                        at: if left {
                            [x0 - 6.0, yy + 0.35 * LABEL_PT]
                        } else {
                            [x1 + 6.0, yy + 0.35 * LABEL_PT]
                        },
                        size: LABEL_PT,
                        anchor: if left { Anchor::End } else { Anchor::Start },
                        ink: Ink::TextSecondary,
                    });
                }
            }
            // The frame.
            out.push(Prim::Polyline {
                points: vec![[x0, fy0], [x1, fy0], [x1, fy1], [x0, fy1], [x0, fy0]],
                width: 1.0,
                ink: Ink::Grid,
            });
            // x ticks: marks on every plot, labels under the last.
            for t in &self.x.ticks {
                let xx = px(*t);
                out.push(Prim::Polyline {
                    points: vec![[xx, fy1], [xx, fy1 + 4.0]],
                    width: 1.0,
                    ink: Ink::Grid,
                });
                if k + 1 == self.plots.len() {
                    out.push(Prim::Text {
                        text: self.x.tick_label(*t),
                        at: [xx, fy1 + 6.0 + LABEL_PT],
                        size: LABEL_PT,
                        anchor: Anchor::Middle,
                        ink: Ink::TextSecondary,
                    });
                }
            }
            // The lines, clipped to the x range, reduced to the pixels.
            for l in &p.lines {
                let Some(a) = (match l.side {
                    Side::Left => &p.left,
                    Side::Right => &p.right,
                }) else {
                    continue;
                };
                let py = |v: f64| fy1 - (fy1 - fy0) * a.position(v).clamp(-0.02, 1.02);
                let inside: Vec<[f64; 2]> = l
                    .points
                    .iter()
                    .filter(|q| q[0] >= self.x.min && q[0] <= self.x.max)
                    .copied()
                    .collect();
                let pts: Vec<[f64; 2]> = m4(&inside, (x1 - x0).max(1.0) as usize)
                    .into_iter()
                    .map(|q| [px(q[0]), py(q[1])])
                    .collect();
                match pts.len() {
                    0 => {}
                    1 => out.push(Prim::Rect {
                        rect: [
                            pts[0][0] - 2.0,
                            pts[0][1] - 2.0,
                            pts[0][0] + 2.0,
                            pts[0][1] + 2.0,
                        ],
                        ink: Ink::Series(l.hue),
                    }),
                    _ => {
                        for seg in dashed(&pts, &scaled(l.dash, l.width)) {
                            out.push(Prim::Polyline {
                                points: seg,
                                width: l.width,
                                ink: Ink::Series(l.hue),
                            });
                        }
                    }
                }
            }
        }
        out.push(Prim::Text {
            text: self.x.title_with_unit(),
            at: [x1, h - pad],
            size: LABEL_PT,
            anchor: Anchor::End,
            ink: Ink::TextSecondary,
        });
        Laid { prims: out, frames }
    }

    /// The x value at a point's distance `at` from the frames' left edge.
    pub fn x_at(&self, frame: [f64; 4], at: f64) -> f64 {
        let t = ((at - frame[0]) / (frame[2] - frame[0])).clamp(0.0, 1.0);
        if self.x.log {
            let (a, b) = (self.x.min.log10(), self.x.max.log10());
            10f64.powf(a + (b - a) * t)
        } else {
            self.x.min + (self.x.max - self.x.min) * t
        }
    }

    /// Each line's value nearest to x (the last row at or before it).
    pub fn values_at(&self, x: f64) -> Vec<(usize, String, f64, f64)> {
        let mut out = Vec::new();
        for (k, p) in self.plots.iter().enumerate() {
            for l in &p.lines {
                let i = l.points.partition_point(|q| q[0] <= x);
                if i > 0 {
                    let q = l.points[i - 1];
                    out.push((k, l.name.clone(), q[0], q[1]));
                }
            }
        }
        out
    }

    /// The view for tools: axes and lines in the tables' units.
    pub fn data(&self) -> Value {
        json!({
            "x": self.x,
            "plots": self.plots,
            "notes": self.notes,
        })
    }

    /// The view as CSV: one block per plot and line, `x,y` rows.
    pub fn csv(&self) -> String {
        let mut s = String::new();
        for (k, p) in self.plots.iter().enumerate() {
            for l in &p.lines {
                s.push_str(&format!(
                    "# plot {}; {} ({}); unit {}\n{},{}\n",
                    k + 1,
                    l.name,
                    l.table,
                    if l.unit.is_empty() { "-" } else { &l.unit },
                    self.x.title,
                    l.column
                ));
                for q in &l.points {
                    s.push_str(&format!("{},{}\n", q[0], q[1]));
                }
                s.push('\n');
            }
        }
        s
    }
}

fn scaled(d: Dash, width: f64) -> Vec<f64> {
    d.pattern().iter().map(|v| v * width.max(1.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runlog::parse_log;
    use std::path::Path;

    fn run(id: &str, label: &str, scale: f64) -> RunLog {
        let log = format!(
            "    Iter       ResU      ResM\n       1   1.0e+00  {}\n       2   5.0e-01  {}\n       3   1.0e-01  {}\n",
            scale,
            scale * 0.5,
            scale * 0.1
        );
        let mut r = RunLog::open_tables(id, label, parse_log(Path::new("flow.log"), &log));
        r.label = label.into();
        r
    }

    fn monitor(runs: &[RunLog]) -> Monitor {
        let mut m = Monitor::default();
        for r in runs {
            m.runs.push(Shown {
                run: r.clone(),
                style: LineStyle::default(),
                hidden: false,
            });
        }
        m.spec = default_spec(&runs[0]);
        m
    }

    #[test]
    fn runs_compare_across_their_table_names() {
        // Invariant (user's Mac test of 0.10.0): a transient run.jsonl
        // first, then steady runs from residuals.csv, all draw their
        // residuals. Broken by a default trace pinned to the first run's
        // table name, which the other runs do not have.
        let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/runs");
        let i18n = I18n::english().unwrap();
        let mut m = Monitor::default();
        m.open(&fx.join("cavity-transient/run.jsonl")).unwrap();
        m.open(&fx.join("cavity-32/flow.log")).unwrap();
        m.open(&fx.join("cavity-48/flow.log")).unwrap();
        let v = m.view(&i18n, None);
        let drawn: Vec<(&str, &str)> = v.plots[0]
            .lines
            .iter()
            .map(|l| (l.run.as_str(), l.name.as_str()))
            .collect();
        for r in &m.runs {
            let id = r.run.id.as_str();
            assert!(
                drawn.iter().any(|d| d.0 == id),
                "run {id} not drawn: {drawn:?}"
            );
        }
    }

    #[test]
    fn residuals_start_on_a_log_axis() {
        // Invariant: a first run shows its residuals, log scaled. Broken
        // by a default spec that drops the group; the window test only
        // sees that some plot exists.
        let m = monitor(&[run("r1", "a", 1.0)]);
        assert_eq!(m.spec.plots.len(), 1);
        assert!(m.spec.plots[0].left.log);
        assert_eq!(m.spec.plots[0].traces.len(), 2);
    }

    #[test]
    fn runs_are_told_apart_automatically() {
        // Invariant (the maintainer's card): one quantity colours each run,
        // several colour each quantity and dash each run. Broken by mixing
        // the two rules; no other test looks at hues.
        let i18n = I18n::english().unwrap();
        let mut m = monitor(&[run("r1", "a", 1.0), run("r2", "b", 2.0)]);
        let v = m.view(&i18n, None);
        let l = &v.plots[0].lines;
        assert_eq!(l.len(), 4);
        assert_eq!((l[0].hue, l[0].dash), (0, Dash::Solid));
        assert_eq!((l[1].hue, l[1].dash), (1, Dash::Solid));
        assert_eq!((l[2].hue, l[2].dash), (0, Dash::Dash));
        assert_eq!(l[2].name, "b · ResU");
        m.spec.plots[0].traces.truncate(1);
        let v = m.view(&i18n, None);
        let l = &v.plots[0].lines;
        assert_eq!((l[0].hue, l[1].hue), (0, 1));
        assert_eq!(l[1].dash, Dash::Solid);
        assert_eq!(l[1].name, "b");
        // A run's own hue wins when the hue tells runs apart.
        m.runs[1].style.hue = Some(4);
        assert_eq!(m.view(&i18n, None).plots[0].lines[1].hue, 4);
    }

    #[test]
    fn a_right_axis_gets_its_own_range() {
        // Invariant: lines on the right axis scale it alone. Broken by one
        // range over both sides.
        let i18n = I18n::english().unwrap();
        let mut m = monitor(&[run("r1", "a", 1000.0)]);
        m.spec.plots[0].left.log = false;
        m.spec.plots[0].traces[1].side = Side::Right;
        let v = m.view(&i18n, None);
        let (l, r) = (
            v.plots[0].left.as_ref().unwrap(),
            v.plots[0].right.as_ref().unwrap(),
        );
        assert!(l.max <= 2.0);
        assert!(r.max >= 1000.0);
        let laid = v.layout(640.0, 400.0, true, &|t, pt| t.len() as f64 * 0.55 * pt);
        assert_eq!(laid.frames.len(), 1);
    }

    #[test]
    fn small_decades_read_as_powers_of_ten() {
        // Invariant: a log axis down to 1e-8 labels its decades 1e-4 …,
        // not 0 (three decimals). Broken by the linear label format on a
        // log axis; the residual plots showed a column of zeros.
        let a = log_axis("r".into(), "-", 1e-8, 1.0);
        let labels: Vec<String> = a.ticks.iter().map(|t| a.tick_label(*t)).collect();
        assert!(labels.contains(&"1e-8".to_string()), "{labels:?}");
        assert!(labels.contains(&"0.01".to_string()), "{labels:?}");
    }

    #[test]
    fn dashes_and_m4_keep_the_shape() {
        // Invariant: a dash pattern cuts a line into its on-pieces, and M4
        // keeps every column's extremes. Broken by a reduction that skips
        // spikes (stride), which the eye would miss in a residual.
        let d = dashed(&[[0.0, 0.0], [10.0, 0.0]], &[2.0, 2.0]);
        assert_eq!(d.len(), 3);
        let mut pts: Vec<[f64; 2]> = (0..1000).map(|k| [k as f64, 0.0]).collect();
        pts[500][1] = 9.0;
        let r = m4(&pts, 10);
        assert!(r.len() <= 40);
        assert!(r.iter().any(|q| q[1] == 9.0));
    }

    #[test]
    fn a_column_no_run_has_is_refused() {
        let m = monitor(&[run("r1", "a", 1.0)]);
        let mut s = m.spec.clone();
        s.plots[0].traces[0].column = "nope".into();
        let e = m.check(&s).unwrap_err();
        assert!(e.contains("ResU"), "{e}");
    }

    #[test]
    fn each_solve_of_a_record_is_a_run_and_new_solves_join() {
        // Invariant: opening a record of three solves lists three runs,
        // and a solve that begins while followed joins as the next run
        // (the card of 2026-12-08). Broken if the solves run on in one
        // run, or if refresh reads the new solve into the old run; the
        // runlog test opens solves one at a time, not through the monitor.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/runs/couette-levels/run.jsonl");
        let text = std::fs::read_to_string(&src).unwrap();
        let d = std::env::temp_dir().join(format!("murmel-solves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let rec = d.join(crate::runjsonl::RUN_JSONL);
        // Cut after the second solve's first iterations.
        let mut seen = 0;
        let mut cut = 0;
        for (k, l) in text.split_inclusive('\n').enumerate() {
            if l.contains("\"type\":\"iteration\",\"iteration\":1,") {
                seen += 1;
                if seen == 3 {
                    cut = text.split_inclusive('\n').take(k).map(str::len).sum();
                    break;
                }
            }
        }
        assert!(cut > 0);
        std::fs::write(&rec, &text[..cut]).unwrap();
        let mut m = Monitor::default();
        m.open(&rec).unwrap();
        assert_eq!(m.runs.len(), 2);
        assert_eq!(m.runs[1].run.label, "taylor_couette_mrf · solve 2");
        assert_eq!(m.open(&d).unwrap().run.id, "r1");
        std::fs::write(&rec, &text).unwrap();
        assert!(m.refresh() > 0);
        assert_eq!(m.runs.len(), 3);
        let rows = |k: usize| m.runs[k].run.table("residuals").unwrap().rows.len();
        assert_eq!((rows(0), rows(1), rows(2)), (80, 80, 80));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Invariant (the maintainer's card of 2027-01-01): a monitored
    /// temperature draws in °C with its axis named so, limits given in
    /// kelvin included, while the view for data keeps the table's values.
    /// Broken by converting the points and not the axis, or both views.
    #[test]
    fn temperatures_draw_in_celsius() {
        let i18n = I18n::english().unwrap();
        let mut r = run("r1", "a", 1.0);
        let c = r.tables[0].columns.len() - 1;
        r.tables[0].columns[c].name = "Outlet temperature".into();
        r.tables[0].columns[c].unit = "K".into();
        let mut m = monitor(&[r]);
        m.spec.plots[0].traces.drain(..1);
        m.spec.plots[0].left.log = false;
        m.spec.plots[0].left.min = Some(273.15);
        let units = crate::shown_units::Units::default();
        let (shown, data) = (m.view(&i18n, Some(&units)), m.view(&i18n, None));
        let (a, b) = (&shown.plots[0].lines[0], &data.plots[0].lines[0]);
        assert_eq!((a.unit.as_str(), b.unit.as_str()), ("°C", "K"));
        assert!((a.points[0][1] - (b.points[0][1] - 273.15)).abs() < 1e-9);
        let axis = shown.plots[0].left.as_ref().unwrap();
        assert!(axis.min.abs() < 1e-9, "{axis:?}");
    }
}
