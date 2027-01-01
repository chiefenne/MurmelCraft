//! The tools of the Run monitor (the maintainer's cards of 2026-12-07):
//! `runs.open`, `runs.close`, `runs.set`, `runs.plot`, `runs.refresh`,
//! `runs.data` and `runs.export`. The runs' tables are read and plotted
//! by [`murmel_engine::runlog`] and [`murmel_engine::monitor`]; the window
//! calls these tools, and so can scripts and agents.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::chart::{ChartColorsResolved, prims_svg};
use murmel_engine::defaults::Kind;
use murmel_engine::monitor::{
    LineStyle, MonitorSpec, PlotSpec, XKind, check_run_style, default_spec,
};
use murmel_engine::theme::Theme;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::export::i18n;
use crate::tools::{object, parse};
use crate::{Diagnostic, Run};

/// The largest picture, pixels a side.
const MAX_SIDE: u32 = 8192;

fn no_runs() -> Diagnostic {
    Diagnostic::new(
        "RUNS002",
        "no run is open in the Run monitor; open one with runs.open",
    )
}

fn bad(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new("RUNS003", m)
}

/// The monitor as tools report it.
pub fn runs_json(s: &Session) -> Value {
    s.runs.summary()
}

/// The run named `name` (id such as `r1`, or its label).
fn run_of(s: &Session, name: &str) -> Result<usize, Diagnostic> {
    if s.runs.runs.is_empty() {
        return Err(no_runs());
    }
    s.runs.run_index(name).ok_or_else(|| {
        let have: Vec<String> = s
            .runs
            .runs
            .iter()
            .map(|r| format!("{} ({})", r.run.id, r.run.label))
            .collect();
        bad(format!("no run {name}; open runs: {}", have.join(", ")))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenInput {
    path: PathBuf,
}

pub(crate) fn runs_open_schema() -> Value {
    object(
        json!({"path": {"type": "string",
            "description": "A FoehnCraft run: its output folder or any file in it (run.jsonl, flow.log, a CSV table); the whole run opens, each solve of its record as a run"}}),
        &["path"],
    )
}

pub(crate) fn runs_open(input: Value, s: &mut Session) -> Run {
    let i: OpenInput = parse(input)?;
    let first = s.runs.runs.is_empty();
    let before = s.runs.runs.len();
    let id = s
        .runs
        .open(&i.path)
        .map_err(|e| Diagnostic::new("RUNS001", e.0))?
        .run
        .id
        .clone();
    // A first run starts from your saved plots, keeping the traces it has.
    if first {
        let k = s.runs.runs.len() - 1;
        let built = default_spec(&s.runs.runs[k].run);
        let mut spec = crate::defaults::fresh(s, Kind::Monitor, built.clone());
        if spec != built {
            for p in spec.plots.iter_mut() {
                p.traces.retain(|t| {
                    s.runs.runs[k]
                        .run
                        .find(&t.column, t.table.as_deref())
                        .is_some()
                });
            }
            spec.plots.retain(|p| !p.traces.is_empty());
            if spec.plots.is_empty() {
                spec.plots = built.plots;
            }
        }
        s.runs.spec = spec;
    }
    Ok(json!({
        "opened": id,
        "new": s.runs.runs.len() > before,
        "runs": runs_json(s),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseInput {
    #[serde(default)]
    run: Option<String>,
}

pub(crate) fn runs_close_schema() -> Value {
    object(
        json!({"run": {"type": "string",
            "description": "The run's id (r1, r2, …) or label; left out: every run"}}),
        &[],
    )
}

pub(crate) fn runs_close(input: Value, s: &mut Session) -> Run {
    let i: CloseInput = parse(input)?;
    match i.run {
        Some(name) => {
            let k = run_of(s, &name)?;
            s.runs.runs.remove(k);
        }
        None => s.runs.runs.clear(),
    }
    if s.runs.runs.is_empty() {
        s.runs.spec = MonitorSpec::default();
    }
    Ok(json!({"runs": runs_json(s)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    run: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    hidden: Option<bool>,
    #[serde(default)]
    style: Option<LineStyle>,
}

fn style_schema() -> Value {
    json!({"type": "object", "additionalProperties": false, "properties": {
        "hue": {"type": "integer", "minimum": 0, "maximum": 5,
                "description": "Series hue of the tokens, 0 to 5"},
        "dash": {"enum": ["solid", "dash", "dot", "dash_dot", "long_dash", "dash_dot_dot"]},
        "width": {"type": "number", "minimum": 0.5, "maximum": 6, "description": "Points"}
    }})
}

pub(crate) fn runs_set_schema() -> Value {
    object(
        json!({
            "run": {"type": "string", "description": "The run's id (r1, …) or label"},
            "label": {"type": "string", "description": "The legend's name, 1 to 80 characters"},
            "hidden": {"type": "boolean", "description": "Leave the run out of the plots"},
            "style": style_schema(),
        }),
        &["run"],
    )
}

pub(crate) fn runs_set(input: Value, s: &mut Session) -> Run {
    let i: SetInput = parse(input)?;
    let k = run_of(s, &i.run)?;
    if let Some(l) = &i.label {
        let l = l.trim();
        if l.is_empty() || l.chars().count() > 80 {
            return Err(bad("a label has 1 to 80 characters"));
        }
        if s.runs
            .runs
            .iter()
            .enumerate()
            .any(|(j, r)| j != k && r.run.label == l)
        {
            return Err(bad(format!("another run is labelled {l}")));
        }
    }
    if let Some(st) = &i.style {
        check_run_style(st).map_err(bad)?;
    }
    if i.hidden == Some(false) {
        let shown = s.runs.runs.iter().filter(|r| !r.hidden).count();
        if s.runs.runs[k].hidden && shown >= murmel_engine::monitor::MAX_RUNS {
            return Err(bad(format!(
                "{} runs are shown, the most one plot tells apart; hide one first",
                murmel_engine::monitor::MAX_RUNS
            )));
        }
    }
    let r = &mut s.runs.runs[k];
    if let Some(l) = i.label {
        r.run.label = l.trim().to_string();
    }
    if let Some(h) = i.hidden {
        r.hidden = h;
    }
    if let Some(st) = i.style {
        r.style = st;
    }
    Ok(json!({"runs": runs_json(s)}))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct PlotInput {
    #[serde(default)]
    plots: Option<Vec<PlotSpec>>,
    #[serde(default)]
    x: Option<XKind>,
    #[serde(default)]
    x_log: Option<bool>,
    /// `null` clears.
    #[serde(default, deserialize_with = "some")]
    x_min: Option<Option<f64>>,
    #[serde(default, deserialize_with = "some")]
    x_max: Option<Option<f64>>,
    #[serde(default)]
    follow: Option<bool>,
}

fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<f64>>, D::Error> {
    Option::<f64>::deserialize(d).map(Some)
}

pub(crate) fn runs_plot_schema() -> Value {
    let axis = json!({"type": "object", "additionalProperties": false, "properties": {
        "log": {"type": "boolean"},
        "min": {"type": "number"},
        "max": {"type": "number"}
    }});
    object(
        json!({
            "plots": {"type": "array", "maxItems": murmel_engine::monitor::MAX_PLOTS,
                "description": "The stacked plots, top first; each draws its traces for every run shown",
                "items": {"type": "object", "additionalProperties": false, "properties": {
                    "traces": {"type": "array", "maxItems": murmel_engine::monitor::MAX_HUES, "items": {
                        "type": "object", "additionalProperties": false, "required": ["column"],
                        "properties": {
                            "column": {"type": "string", "description": "A column of the runs' tables (runs.open lists them)"},
                            "table": {"type": "string", "description": "The table (file stem, log for flow.log); left out: the first that has the column"},
                            "side": {"enum": ["left", "right"]},
                            "style": style_schema()
                        }}},
                    "left": axis.clone(),
                    "right": axis
                }}},
            "x": {"enum": ["index", "time"], "description": "Iteration or step (index) or simulated time"},
            "x_log": {"type": "boolean"},
            "x_min": {"type": ["number", "null"], "description": "null: the data's"},
            "x_max": {"type": ["number", "null"]},
            "follow": {"type": "boolean", "description": "The window reads what the runs append, once a second"}
        }),
        &[],
    )
}

pub(crate) fn runs_plot(input: Value, s: &mut Session) -> Run {
    let i: PlotInput = parse(input)?;
    let mut spec = s.runs.spec.clone();
    if let Some(p) = i.plots {
        spec.plots = p;
    }
    if let Some(x) = i.x {
        if x != spec.x {
            spec.x_min = None;
            spec.x_max = None;
        }
        spec.x = x;
    }
    if let Some(v) = i.x_log {
        spec.x_log = v;
    }
    if let Some(v) = i.x_min {
        spec.x_min = v;
    }
    if let Some(v) = i.x_max {
        spec.x_max = v;
    }
    if let Some(v) = i.follow {
        spec.follow = v;
    }
    if !s.runs.runs.is_empty() {
        s.runs.check(&spec).map_err(bad)?;
    } else if !spec.plots.iter().all(|p| p.traces.is_empty()) {
        return Err(no_runs());
    }
    s.runs.spec = spec;
    Ok(json!({"spec": s.runs.spec}))
}

pub(crate) fn runs_refresh(input: Value, s: &mut Session) -> Run {
    let _: serde_json::Map<String, Value> = parse(input)?;
    let rows = s.runs.refresh();
    Ok(json!({"new_rows": rows, "runs": runs_json(s)}))
}

pub(crate) fn runs_data(input: Value, s: &mut Session) -> Run {
    let _: serde_json::Map<String, Value> = parse(input)?;
    if s.runs.runs.is_empty() {
        return Err(no_runs());
    }
    Ok(s.runs.view(&i18n()?, None).data())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportInput {
    path: PathBuf,
    #[serde(default)]
    width: Option<f64>,
    #[serde(default)]
    height: Option<f64>,
    #[serde(default)]
    scale: Option<f64>,
    #[serde(default)]
    theme: Option<Theme>,
}

pub(crate) fn runs_export_schema() -> Value {
    object(
        json!({
            "path": {"type": "string", "description": "A .png, .svg or .csv file"},
            "width": {"type": "number", "minimum": 160, "maximum": 4096, "description": "Points (default 960)"},
            "height": {"type": "number", "minimum": 120, "maximum": 4096, "description": "Points (default 540)"},
            "scale": {"type": "number", "exclusiveMinimum": 0, "maximum": 8, "description": "PNG pixels a point (default 2)"},
            "theme": {"enum": ["dark", "light"]}
        }),
        &["path"],
    )
}

pub(crate) fn runs_export(input: Value, s: &mut Session) -> Run {
    let e: ExportInput = parse(input)?;
    if s.runs.runs.is_empty() {
        return Err(no_runs());
    }
    let view = s.runs.view(&i18n()?, Some(&s.units));
    let (w, h) = (e.width.unwrap_or(960.0), e.height.unwrap_or(540.0));
    if !(160.0..=4096.0).contains(&w) || !(120.0..=4096.0).contains(&h) {
        return Err(bad(format!(
            "{w} x {h} points is outside 160..4096 x 120..4096"
        )));
    }
    let dark = e.theme.unwrap_or(s.theme).is_dark(None);
    let colors = ChartColorsResolved::new(&s.tokens, dark);
    let ext = e
        .path
        .extension()
        .and_then(|x| x.to_str())
        .map(str::to_ascii_lowercase);
    let write_err =
        |x: std::io::Error| Diagnostic::new("EXPORT002", format!("{}: {x}", e.path.display()));
    let (pw, ph) = match ext.as_deref() {
        Some("csv") => {
            std::fs::write(&e.path, view.csv()).map_err(write_err)?;
            (0.0, 0.0)
        }
        Some("svg") => {
            let measure = |t: &str, pt: f64| t.chars().count() as f64 * 0.55 * pt;
            let laid = view.layout(w, h, true, &measure);
            std::fs::write(&e.path, prims_svg(&view.title, laid.prims, w, h, &colors))
                .map_err(write_err)?;
            (w, h)
        }
        Some("png") => {
            let scale = e.scale.unwrap_or(2.0);
            if !(scale > 0.0 && scale <= 8.0) {
                return Err(bad(format!("scale {scale} is outside 0 to 8")));
            }
            let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
            if pw > MAX_SIDE || ph > MAX_SIDE || pw == 0 || ph == 0 {
                return Err(bad(format!("{pw} x {ph} pixels is outside 1..{MAX_SIDE}")));
            }
            let rgba = murmel_render::overlay::prims_picture(
                pw,
                ph,
                scale as f32,
                &colors,
                &|w, h, measure| view.layout(w, h, true, measure).prims,
            )
            .map_err(|x| Diagnostic::new(x.code, x.message))?;
            murmel_render::write_png_with(&e.path, pw, ph, &rgba, None)
                .map_err(|x| Diagnostic::new(x.code, x.message))?;
            (pw as f64, ph as f64)
        }
        _ => {
            return Err(bad(format!(
                "{}: the plots are written as .png, .svg or .csv",
                e.path.display()
            )));
        }
    };
    Ok(json!({
        "files": [e.path],
        "width": pw,
        "height": ph,
        "notes": view.notes,
    }))
}
