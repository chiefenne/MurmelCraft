//! FoehnCraft's run record `run.jsonl` (format `foehncraft.run_record`
//! 2.0) for the Run monitor (the maintainer's cards of 2026-12-08: the
//! record comes first, the CSV tables give the rest, `flow.log` only when
//! neither is there; each solve of a record is a run of its own).
//!
//! One JSON object a line, flushed as the run goes on. The monitor reads:
//!
//! - `header`: the case's name.
//! - `iteration` (steady, every iteration): `momentum` [3], `continuity`,
//!   `turbulence` […], `scalars` […], `bicgstab` [3], `cg`, `krylov`,
//!   `pseudo_step`, into the table `residuals` with the names of
//!   `residuals.csv` (`momentum_x`, …, `continuity`, `bicgstab_x`, `cg`), so
//!   lines of a run read from the record and of one read from the CSV match.
//! - `step` (transient, every step): `time`, `dt`, `cfl`, the residuals,
//!   `outer`, `cg`, into `history` (the names of `history.csv`).
//! - `balance`: the numbers of the energy balance, into `balance`, at the
//!   iteration it names or else the step before it.
//! - `columns` + `table_row`: the log's table at the log's interval (every
//!   column it has: residuals, monitors such as a rotor's torque), into
//!   `log` with the log's names and units.
//!
//! A solve begins again at iteration (or step) 1: an index lower than the
//! last starts the next solve (the levels of a grid study). The record is
//! followed by its byte offset like a CSV table.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::runlog::{Column, Role, RunError, Source, Table};

/// The record's file name in a run folder.
pub const RUN_JSONL: &str = "run.jsonl";
/// The largest record read, bytes.
const MAX_FILE: u64 = 1 << 30;

/// The tables a record fills; a CSV table of the same name is left out.
pub const TABLES: [&str; 4] = ["residuals", "history", "balance", "log"];

/// The order of `balance.csv`; other numbers follow by name.
const BALANCE: [&str; 11] = [
    "mass_outflow",
    "mass_relative",
    "kinetic_energy",
    "storage",
    "boundary_power",
    "body_force_power",
    "viscous_dissipation",
    "numerical_dissipation",
    "numerical_relative",
    "pressure_dissipation",
    "scheme_dissipation",
];

/// A log column of a `columns` record.
#[derive(Clone, Debug, PartialEq)]
struct LogColumn {
    id: String,
    column: Column,
}

/// The reader of one solve of a record, followed by its byte offset.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Jsonl {
    pub path: PathBuf,
    /// The solve this run shows (0: the first).
    pub solve: usize,
    /// The solves seen in the record so far (at least 1 once a row came).
    pub solves: usize,
    /// Whether the first line is a FoehnCraft run record.
    pub headed: bool,
    pub case: Option<String>,
    offset: u64,
    rest: String,
    /// The last iteration or step read, any solve.
    last: Option<f64>,
    /// The step (or iteration) a balance without one belongs to.
    at: f64,
    scalars: Vec<String>,
    turbulence: Vec<String>,
    /// The log's index column and columns.
    first: String,
    log: Vec<LogColumn>,
}

fn residual(name: &str) -> Column {
    Column {
        name: name.to_string(),
        unit: "-".into(),
        label: "scaled residual".into(),
        group: "residual".into(),
        role: Role::Value,
        log: true,
    }
}

fn linear(name: &str) -> Column {
    Column {
        name: name.to_string(),
        unit: "-".into(),
        label: "iterations".into(),
        group: "linear".into(),
        role: Role::Value,
        log: false,
    }
}

fn plain(name: &str, unit: &str, label: &str) -> Column {
    Column {
        name: name.to_string(),
        unit: unit.to_string(),
        label: label.to_string(),
        ..Column::default()
    }
}

fn index(name: &str) -> Column {
    Column {
        name: name.to_string(),
        unit: "-".into(),
        group: "index".into(),
        role: Role::Index,
        ..Column::default()
    }
}

/// The unit of a number of the balance, by its name.
fn balance_unit(name: &str) -> &'static str {
    if name.ends_with("_relative") {
        "-"
    } else if name.starts_with("mass") {
        "kg/s"
    } else if name.ends_with("_energy") {
        "J"
    } else {
        "W"
    }
}

/// A log column's name without its unit in brackets (`Time [s]`).
fn bare(name: &str) -> String {
    match name.rfind(" [") {
        Some(k) if name.ends_with(']') => name[..k].trim().to_string(),
        _ => name.trim().to_string(),
    }
}

/// Add a row to the table `name`, making the table and any column it
/// lacks (earlier rows get no value there).
fn push(
    tables: &mut Vec<Table>,
    name: &str,
    path: &Path,
    case: &Option<String>,
    at: (Column, f64),
    values: Vec<(Column, f64)>,
) {
    let k = match tables
        .iter()
        .position(|t| t.name == name && t.source == Source::Jsonl)
    {
        Some(k) => k,
        None => {
            let mut t = Table::empty(name.to_string(), path.to_path_buf(), Source::Jsonl);
            t.format = "foehncraft.run_record".into();
            t.version = 2;
            t.case = case.clone();
            t.columns.push(at.0.clone());
            tables.push(t);
            tables.len() - 1
        }
    };
    let t = &mut tables[k];
    let mut row = vec![f64::NAN; t.columns.len()];
    row[0] = at.1;
    for (c, v) in values {
        let j = match t.columns.iter().position(|o| o.name == c.name) {
            Some(j) => j,
            None => {
                t.columns.push(c);
                for r in t.rows.iter_mut() {
                    r.push(f64::NAN);
                }
                row.push(f64::NAN);
                t.columns.len() - 1
            }
        };
        row[j] = v;
    }
    t.rows.push(row);
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect())
        .unwrap_or_default()
}

impl Jsonl {
    /// A reader of solve `solve` (from 0) of the record at `path`.
    pub fn new(path: &Path, solve: usize) -> Jsonl {
        Jsonl {
            path: path.to_path_buf(),
            solve,
            ..Jsonl::default()
        }
    }

    /// Read what the record appended into `tables` (this solve's rows
    /// only); the number of new rows. A record that became shorter is
    /// read again from its start.
    pub fn read(&mut self, tables: &mut Vec<Table>) -> Result<usize, RunError> {
        let shown = self.path.display().to_string();
        let fail = |e: std::io::Error| RunError(format!("{shown}: {e}"));
        let mut f = std::fs::File::open(&self.path).map_err(fail)?;
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len > MAX_FILE {
            return Err(RunError(format!(
                "{}: {} MB is over the {} MB a record may have",
                self.path.display(),
                len >> 20,
                MAX_FILE >> 20
            )));
        }
        if len < self.offset {
            *self = Jsonl::new(&self.path.clone(), self.solve);
            tables.retain(|t| t.source != Source::Jsonl);
        }
        if len == self.offset {
            return Ok(0);
        }
        f.seek(SeekFrom::Start(self.offset)).map_err(fail)?;
        let mut buf = Vec::new();
        f.take(len - self.offset)
            .read_to_end(&mut buf)
            .map_err(fail)?;
        self.offset += buf.len() as u64;
        let mut text = std::mem::take(&mut self.rest);
        text.push_str(&String::from_utf8_lossy(&buf));
        let cut = text.rfind('\n').map_or(0, |k| k + 1);
        self.rest = text[cut..].to_string();
        let before: usize = tables
            .iter()
            .filter(|t| t.source == Source::Jsonl)
            .map(|t| t.rows.len())
            .sum();
        for line in text[..cut].lines() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            // A line that is no JSON (a cut write) is left out.
            if let Ok(rec) = serde_json::from_str::<Value>(l) {
                self.record(&rec, tables);
            }
        }
        let after: usize = tables
            .iter()
            .filter(|t| t.source == Source::Jsonl)
            .map(|t| t.rows.len())
            .sum();
        Ok(after.saturating_sub(before))
    }

    /// Whether the row with index `i` belongs to this run's solve; an
    /// index lower than the last begins the next solve.
    fn mine(&mut self, i: f64) -> bool {
        match self.last {
            None => self.solves = 1,
            Some(l) if i < l => self.solves += 1,
            Some(_) => {}
        }
        self.last = Some(i);
        self.solves == self.solve + 1
    }

    fn record(&mut self, rec: &Value, tables: &mut Vec<Table>) {
        let kind = rec["type"].as_str().unwrap_or("");
        if !self.headed {
            if kind == "header" && rec["format"].as_str() == Some("foehncraft.run_record") {
                self.headed = true;
                self.case = rec["case"].as_str().map(str::to_string);
            }
            return;
        }
        match kind {
            "columns" => self.columns(rec),
            "iteration" | "step" => {
                let steady = kind == "iteration";
                let Some(i) = num(&rec[kind]) else { return };
                if !self.mine(i) {
                    return;
                }
                self.at = i;
                let mut v: Vec<(Column, f64)> = Vec::new();
                if !steady {
                    let mut time = plain("time", "s", "simulated time");
                    time.role = Role::Time;
                    time.group = "time".into();
                    v.extend(num(&rec["time"]).map(|x| (time, x)));
                    v.extend(num(&rec["dt"]).map(|x| (plain("dt", "s", "time step"), x)));
                    v.extend(
                        num(&rec["cfl"]).map(|x| (plain("cfl", "-", "largest Courant number"), x)),
                    );
                }
                for (c, x) in ["x", "y", "z"].iter().zip(nums(&rec["momentum"])) {
                    v.push((residual(&format!("momentum_{c}")), x));
                }
                v.extend(num(&rec["continuity"]).map(|x| (residual("continuity"), x)));
                for (k, x) in nums(&rec["turbulence"]).into_iter().enumerate() {
                    let n = self
                        .turbulence
                        .get(k)
                        .cloned()
                        .unwrap_or_else(|| format!("turbulence_{}", k + 1));
                    v.push((residual(&n), x));
                }
                for (k, x) in nums(&rec["scalars"]).into_iter().enumerate() {
                    let n = self
                        .scalars
                        .get(k)
                        .cloned()
                        .unwrap_or_else(|| format!("scalar_{}", k + 1));
                    v.push((residual(&n), x));
                }
                if steady {
                    for (c, x) in ["x", "y", "z"].iter().zip(nums(&rec["bicgstab"])) {
                        v.push((linear(&format!("bicgstab_{c}")), x));
                    }
                } else {
                    v.extend(num(&rec["outer"]).map(|x| (linear("outer"), x)));
                }
                v.extend(num(&rec["cg"]).map(|x| (linear("cg"), x)));
                v.extend(num(&rec["krylov"]).map(|x| (linear("krylov"), x)));
                v.extend(
                    num(&rec["pseudo_step"]).map(|x| (plain("pseudo_step", "s", "pseudo step"), x)),
                );
                let (table, at) = if steady {
                    ("residuals", "iteration")
                } else {
                    ("history", "step")
                };
                push(tables, table, &self.path, &self.case, (index(at), i), v);
            }
            "balance" => {
                let (at, i) = match num(&rec["iteration"]) {
                    Some(i) => ("iteration", i),
                    None => match num(&rec["step"]) {
                        Some(i) => ("step", i),
                        None => (
                            if tables.iter().any(|t| t.name == "history") {
                                "step"
                            } else {
                                "iteration"
                            },
                            self.at,
                        ),
                    },
                };
                // A balance at the end of a solve: its iteration is the
                // solve's last, so it never begins a solve.
                if self.solves != self.solve + 1 {
                    return;
                }
                let Some(o) = rec.as_object() else { return };
                let mut names: Vec<&String> = o
                    .iter()
                    .filter(|(k, x)| x.is_number() && *k != "iteration" && *k != "step")
                    .map(|(k, _)| k)
                    .collect();
                names.sort_by_key(|k| {
                    (
                        BALANCE.iter().position(|b| b == k).unwrap_or(BALANCE.len()),
                        (*k).clone(),
                    )
                });
                let v = names
                    .into_iter()
                    .filter_map(|k| {
                        num(&o[k]).map(|x| (plain(k, balance_unit(k), "energy balance"), x))
                    })
                    .collect();
                push(tables, "balance", &self.path, &self.case, (index(at), i), v);
            }
            "table_row" => {
                let Some(i) = num(&rec["index"]) else { return };
                if !self.mine(i) {
                    return;
                }
                let Some(vals) = rec["values"].as_object() else {
                    return;
                };
                let mut v = Vec::new();
                for (id, x) in vals {
                    let Some(x) = num(x) else { continue };
                    let c = match self.log.iter().find(|c| &c.id == id) {
                        Some(c) => c.column.clone(),
                        None => plain(id, "", ""),
                    };
                    v.push((c, x));
                }
                // The order of the columns record, not of the names.
                v.sort_by_key(|(c, _)| {
                    self.log
                        .iter()
                        .position(|o| o.column.name == c.name)
                        .unwrap_or(usize::MAX)
                });
                let first = if self.first.is_empty() {
                    "Iter".to_string()
                } else {
                    self.first.clone()
                };
                push(tables, "log", &self.path, &self.case, (index(&first), i), v);
            }
            _ => {}
        }
    }

    /// The log's columns, and the names of the turbulence and scalar
    /// residuals in the order the rows give them.
    fn columns(&mut self, rec: &Value) {
        if let Some(f) = rec["first"].as_str() {
            self.first = bare(f);
        }
        let Some(cols) = rec["columns"].as_array() else {
            return;
        };
        let mut log = Vec::new();
        let (mut scalars, mut turbulence) = (Vec::new(), Vec::new());
        for c in cols {
            let id = c["id"].as_str().unwrap_or("").to_string();
            let name = bare(c["name"].as_str().unwrap_or(&id));
            let unit = c["unit"].as_str().unwrap_or("").to_string();
            let group = c["group"].as_str().unwrap_or("").to_string();
            let mut column = plain(&name, if unit.is_empty() { "-" } else { &unit }, &id);
            column.group = group.clone();
            if id.starts_with("residual.") {
                column.group = "residual".into();
                column.log = true;
            } else if id.starts_with("linear.") {
                column.group = "linear".into();
            } else if id == "time.simulated" {
                column.role = Role::Time;
                column.group = "time".into();
            }
            if let Some(n) = id.strip_prefix("residual.scalars.") {
                scalars.push(if n == "energy" {
                    "energy".to_string()
                } else {
                    format!("scalar_{n}")
                });
            }
            if let Some(n) = id.strip_prefix("residual.turbulence.") {
                turbulence.push(n.to_string());
            }
            log.push(LogColumn { id, column });
        }
        self.log = log;
        if !scalars.is_empty() {
            self.scalars = scalars;
        }
        if !turbulence.is_empty() {
            self.turbulence = turbulence;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, text: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("murmel-jsonl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(RUN_JSONL);
        std::fs::write(&p, text).unwrap();
        p
    }

    const HEAD: &str = r#"{"type":"header","format":"foehncraft.run_record","format_version":"2.0","case":"duct"}
{"type":"columns","table":"iteration","first":"Iter","columns":[{"id":"residual.momentum.u","name":"ResU","group":"scaled residuals","unit":""},{"id":"residual.turbulence.k","name":"ResK","group":"scaled residuals","unit":""},{"id":"rotor.rotor.torque","name":"Torque rotor","group":"rotors","unit":"N m"}]}
"#;

    fn it(i: u32, r: f64) -> String {
        format!(
            "{{\"type\":\"iteration\",\"iteration\":{i},\"momentum\":[{r},0.5,0.0],\"continuity\":{r},\"bicgstab\":[3,3,0],\"cg\":4,\"scalars\":[],\"turbulence\":[{r}]}}\n"
        )
    }

    #[test]
    fn reads_iterations_log_rows_and_balance() {
        let mut text = HEAD.to_string();
        text += &it(1, 1.0);
        text += r#"{"type":"table_row","table":"iteration","index":1,"values":{"residual.momentum.u":1.0,"rotor.rotor.torque":-2.5e-6}}"#;
        text += "\n";
        text += &it(2, 0.1);
        text += r#"{"type":"balance","mass_outflow":0.0,"kinetic_energy":5e-4,"heat":{"q":1},"iteration":2}"#;
        text += "\n";
        let p = write("one", &text);
        let mut j = Jsonl::new(&p, 0);
        let mut tables = Vec::new();
        assert_eq!(j.read(&mut tables).unwrap(), 4);
        assert!(j.headed);
        assert_eq!(j.case.as_deref(), Some("duct"));
        assert_eq!(j.solves, 1);
        let res = tables.iter().find(|t| t.name == "residuals").unwrap();
        let names: Vec<&str> = res.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "iteration",
                "momentum_x",
                "momentum_y",
                "momentum_z",
                "continuity",
                "k",
                "bicgstab_x",
                "bicgstab_y",
                "bicgstab_z",
                "cg"
            ]
        );
        assert_eq!(res.rows.len(), 2);
        assert_eq!(res.rows[1][1], 0.1);
        assert!(res.columns[1].log && res.columns[1].group == "residual");
        let log = tables.iter().find(|t| t.name == "log").unwrap();
        assert_eq!(log.columns[0].name, "Iter");
        let torque = log.column("Torque rotor").unwrap();
        assert_eq!(log.columns[torque].unit, "N m");
        assert_eq!(log.rows[0][torque], -2.5e-6);
        let bal = tables.iter().find(|t| t.name == "balance").unwrap();
        assert_eq!(bal.columns[1].name, "mass_outflow");
        assert_eq!(bal.columns[2].unit, "J");
        assert_eq!(bal.rows, vec![vec![2.0, 0.0, 5e-4]]);
        // Appended rows, a line cut in the middle of its write.
        let cut = it(3, 0.01);
        let (a, b) = cut.split_at(20);
        std::fs::write(&p, format!("{text}{a}")).unwrap();
        assert_eq!(j.read(&mut tables).unwrap(), 0);
        std::fs::write(&p, format!("{text}{a}{b}")).unwrap();
        assert_eq!(j.read(&mut tables).unwrap(), 1);
        let res = tables.iter().find(|t| t.name == "residuals").unwrap();
        assert_eq!(res.rows.len(), 3);
    }

    #[test]
    fn each_solve_is_read_on_its_own() {
        let mut text = HEAD.to_string();
        for i in 1..=3 {
            text += &it(i, 1.0);
        }
        text += r#"{"type":"balance","mass_outflow":0.0,"iteration":3}"#;
        text += "\n";
        for i in 1..=5 {
            text += &it(i, 0.5);
        }
        let p = write("solves", &text);
        let mut first = Vec::new();
        let mut a = Jsonl::new(&p, 0);
        a.read(&mut first).unwrap();
        assert_eq!(a.solves, 2);
        let res = first.iter().find(|t| t.name == "residuals").unwrap();
        assert_eq!(res.rows.len(), 3);
        assert_eq!(
            first
                .iter()
                .find(|t| t.name == "balance")
                .unwrap()
                .rows
                .len(),
            1
        );
        let mut second = Vec::new();
        let mut b = Jsonl::new(&p, 1);
        b.read(&mut second).unwrap();
        let res = second.iter().find(|t| t.name == "residuals").unwrap();
        assert_eq!(res.rows.len(), 5);
        assert_eq!(res.rows[0][1], 0.5);
        assert!(!second.iter().any(|t| t.name == "balance"));
    }

    #[test]
    fn steps_read_time_and_a_balance_without_index() {
        let text = r#"{"type":"header","format":"foehncraft.run_record","case":"cav"}
{"type":"step","step":1,"time":0.1,"dt":0.1,"cfl":0.99,"momentum":[1.0,0.0,0.0],"continuity":0.12,"outer":1,"cg":18,"scalars":[],"turbulence":[]}
{"type":"balance","mass_outflow":0.0,"storage":5e-4}
{"type":"step","step":2,"time":0.2,"dt":0.1,"cfl":1.5,"momentum":[0.5,0.1,0.0],"continuity":0.05,"outer":1,"cg":12,"scalars":[],"turbulence":[]}
"#;
        let p = write("steps", text);
        let mut tables = Vec::new();
        Jsonl::new(&p, 0).read(&mut tables).unwrap();
        let h = tables.iter().find(|t| t.name == "history").unwrap();
        assert_eq!(h.time_column(), Some(1));
        assert_eq!(h.index_column(), 0);
        assert_eq!(h.rows.len(), 2);
        assert_eq!(h.column("outer").map(|k| h.rows[0][k]), Some(1.0));
        let b = tables.iter().find(|t| t.name == "balance").unwrap();
        assert_eq!(b.columns[0].name, "step");
        assert_eq!(b.rows[0][0], 1.0);
        assert_eq!(b.columns[2].unit, "W");
    }

    #[test]
    fn other_json_lines_are_no_record() {
        let p = write("other", "{\"type\":\"iteration\",\"iteration\":1}\n");
        let mut j = Jsonl::new(&p, 0);
        let mut tables = Vec::new();
        j.read(&mut tables).unwrap();
        assert!(!j.headed);
        assert!(tables.is_empty());
    }
}
