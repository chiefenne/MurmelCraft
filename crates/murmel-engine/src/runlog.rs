//! The tables of FoehnCraft runs for the Run monitor (the maintainer's
//! cards of 2026-12-07): read without the solver, followed while a run
//! goes on, and compared between runs.
//!
//! Three sources, in this order of trust:
//!
//! - **CSV with a TOML header** (`version = 2`, the format the maintainer
//!   chose): `#` lines whose text after `# ` is TOML (`format`, `version`,
//!   `case`, `[columns]` keyed by the header text with `unit`, `label`,
//!   `group`, `role`, `scale`), then the CSV header row and the rows.
//! - **CSV of version 1** (FoehnCraft D75 before 2026-12): the line
//!   `# format foehncraft-<kind> 1; …; case <name>` and a free-text
//!   `# units:` line (`ResU ResV ResW - (scaled residual), time s`), read
//!   by matching the header's names; what cannot be matched has no unit.
//! - **`flow.log` text** (fallback, so a log alone opens): every table of
//!   whitespace-separated numbers under a header row of names (units in
//!   brackets, `Time [s]`); repeated header rows continue the table.
//!
//! A table is followed by its byte offset: [`Table::refresh`] reads what
//! was appended since, keeps a cut last line for the next read, and reads
//! the file again from the start when it became shorter (a restart that
//! rewrote it).

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

/// The largest file read, bytes.
const MAX_FILE: u64 = 1 << 30;
/// The log of a FoehnCraft run.
pub const FLOW_LOG: &str = "flow.log";

/// Why a run cannot be read (RUNS001).
#[derive(Clone, Debug, PartialEq)]
pub struct RunError(pub String);

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(m: impl Into<String>) -> Result<T, RunError> {
    Err(RunError(m.into()))
}

/// What a column holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The iteration or step counter.
    Index,
    /// Simulated time.
    Time,
    #[default]
    Value,
}

/// One column: its name in the header, unit (empty: none known, `-`:
/// dimensionless), words, group and whether a log axis suits it.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
pub struct Column {
    pub name: String,
    pub unit: String,
    pub label: String,
    pub group: String,
    pub role: Role,
    pub log: bool,
}

/// Where a table comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// CSV with the TOML header.
    Toml,
    /// CSV of version 1 (or a plain CSV).
    Csv,
    /// A table of `flow.log`.
    Log,
    /// A table of the run record `run.jsonl` (`runjsonl.rs`).
    Jsonl,
}

/// One table of a run, followed by its byte offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// `residuals`, `monitors`, … (the file's stem), or for a table of the
    /// log `log` and, after the first, `log.<first column>`.
    pub name: String,
    pub path: PathBuf,
    pub source: Source,
    /// `foehncraft-monitors`, empty when the file names none.
    pub format: String,
    pub version: u32,
    pub case: Option<String>,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<f64>>,
    /// Bytes of the file read so far.
    offset: u64,
    /// The cut end of the last read, read again next time.
    rest: String,
    /// Whether the header has been read.
    headed: bool,
}

/// What a column's name says about it, for files without a header.
fn guess(name: &str) -> Column {
    let low = name.to_ascii_lowercase();
    let mut c = Column {
        name: name.to_string(),
        ..Column::default()
    };
    if matches!(
        low.as_str(),
        "iteration" | "iter" | "step" | "outer" | "it" | "index"
    ) {
        c.role = Role::Index;
        c.group = "index".into();
    } else if low == "time" || low == "t" {
        c.role = Role::Time;
        c.unit = "s".into();
        c.group = "time".into();
    } else if low.starts_with("res") || low.starts_with("residual") {
        c.unit = "-".into();
        c.group = "residual".into();
        c.log = true;
    }
    c
}

/// Split a CSV line (no quoting: FoehnCraft writes none).
fn cells(line: &str) -> impl Iterator<Item = &str> {
    line.split(',').map(str::trim)
}

fn number(s: &str) -> f64 {
    let t = s.trim().trim_matches('"');
    match t.to_ascii_lowercase().as_str() {
        "inf" | "+inf" | "infinity" => f64::INFINITY,
        "-inf" | "-infinity" => f64::NEG_INFINITY,
        _ => t.parse::<f64>().unwrap_or(f64::NAN),
    }
}

/// The TOML header of version 2: the `#` lines with `# ` (or `#`) taken
/// off, parsed as TOML.
fn toml_header(lines: &[&str]) -> Option<toml::Table> {
    let text: String = lines
        .iter()
        .map(|l| {
            let t = l.strip_prefix('#').unwrap_or(l);
            let t = t.strip_prefix(' ').unwrap_or(t);
            format!("{t}\n")
        })
        .collect();
    let t: toml::Table = text.parse().ok()?;
    t.contains_key("format").then_some(t)
}

/// The units of a version-1 `# units:` line, by the header's names:
/// `ResU ResV ResW - (scaled residual), time s, Fx N` gives each name its
/// unit; the words in brackets become the label.
fn units_v1(line: &str, names: &[String]) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    // Split at commas and semicolons outside brackets.
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (k, ch) in line.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' | ';' if depth == 0 => {
                parts.push(&line[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    parts.push(&line[start..]);
    // Words in brackets name the parts before them that have none
    // (`momentum_x -, momentum_y -, continuity - (scaled residuals)`).
    let mut labels: Vec<String> = vec![String::new(); parts.len()];
    let mut carry = String::new();
    for (k, p) in parts.iter().enumerate().rev() {
        if let Some(b) = p.find('(') {
            carry = p[b + 1..].trim().trim_end_matches(')').trim().to_string();
        }
        labels[k] = carry.clone();
    }
    for (p, label) in parts.into_iter().zip(labels) {
        let p = p.trim();
        let main = match p.find('(') {
            Some(k) => p[..k].trim(),
            None => p,
        };
        let words: Vec<&str> = main.split_whitespace().collect();
        let mut named = Vec::new();
        let mut k = 0;
        while k < words.len() && names.iter().any(|n| n == words[k]) {
            named.push(words[k]);
            k += 1;
        }
        if named.is_empty() {
            continue;
        }
        let unit = words[k..].join(" ");
        for n in named {
            out.insert(n.to_string(), (unit.clone(), label.clone()));
        }
    }
    out
}

impl Table {
    pub(crate) fn empty(name: String, path: PathBuf, source: Source) -> Table {
        Table {
            name,
            path,
            source,
            format: String::new(),
            version: 0,
            case: None,
            columns: Vec::new(),
            rows: Vec::new(),
            offset: 0,
            rest: String::new(),
            headed: false,
        }
    }

    /// Read a CSV table of a run (version 2, version 1 or plain with a
    /// header row).
    pub fn read_csv(path: &Path) -> Result<Table, RunError> {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut t = Table::empty(name, path.to_path_buf(), Source::Csv);
        t.refresh()?;
        if !t.headed {
            return err(format!("{}: no header row", path.display()));
        }
        Ok(t)
    }

    /// The column named `name`.
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }

    /// The index column (the first with role index, else the first).
    pub fn index_column(&self) -> usize {
        self.columns
            .iter()
            .position(|c| c.role == Role::Index)
            .unwrap_or(0)
    }

    /// The time column, if the table has one.
    pub fn time_column(&self) -> Option<usize> {
        self.columns.iter().position(|c| c.role == Role::Time)
    }

    /// Read what was appended since the last read; the number of new rows.
    /// A file that became shorter is read again from its start.
    pub fn refresh(&mut self) -> Result<usize, RunError> {
        if matches!(self.source, Source::Log | Source::Jsonl) {
            return Ok(0);
        }
        let mut f = std::fs::File::open(&self.path)
            .or_else(|e| err(format!("{}: {e}", self.path.display())))?;
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len > MAX_FILE {
            return err(format!(
                "{}: {} MB is over the {} MB a table may have",
                self.path.display(),
                len >> 20,
                MAX_FILE >> 20
            ));
        }
        if len < self.offset {
            let fresh = Table::empty(self.name.clone(), self.path.clone(), Source::Csv);
            *self = fresh;
        }
        if len == self.offset {
            return Ok(0);
        }
        f.seek(SeekFrom::Start(self.offset))
            .or_else(|e| err(format!("{}: {e}", self.path.display())))?;
        let mut buf = Vec::new();
        f.take(len - self.offset)
            .read_to_end(&mut buf)
            .or_else(|e| err(format!("{}: {e}", self.path.display())))?;
        self.offset += buf.len() as u64;
        let mut text = std::mem::take(&mut self.rest);
        text.push_str(&String::from_utf8_lossy(&buf));
        // Keep a line without its end for the next read.
        let cut = match text.rfind('\n') {
            Some(k) => k + 1,
            None => 0,
        };
        self.rest = text[cut..].to_string();
        let done = &text[..cut];
        let before = self.rows.len();
        if !self.headed {
            self.read_head(done)?;
        } else {
            self.read_rows(done);
        }
        Ok(self.rows.len() - before)
    }

    /// The header (comment lines and the header row) and the rows after it.
    fn read_head(&mut self, text: &str) -> Result<(), RunError> {
        let mut comments = Vec::new();
        let mut consumed = 0;
        let mut header = None;
        for line in text.split_inclusive('\n') {
            consumed += line.len();
            let l = line.trim_end_matches(['\n', '\r']);
            if l.starts_with('#') {
                comments.push(l);
                continue;
            }
            if l.trim().is_empty() {
                continue;
            }
            header = Some(l.to_string());
            break;
        }
        let Some(header) = header else {
            // No header row yet: read it all again next time.
            self.rest = format!("{text}{}", self.rest);
            return Ok(());
        };
        let names: Vec<String> = cells(&header).map(str::to_string).collect();
        if let Some(h) = toml_header(&comments) {
            self.source = Source::Toml;
            self.format = h
                .get("format")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            self.version = h.get("version").and_then(|v| v.as_integer()).unwrap_or(2) as u32;
            self.case = h.get("case").and_then(|v| v.as_str()).map(str::to_string);
            let cols = h.get("columns").and_then(|v| v.as_table());
            self.columns = names
                .iter()
                .map(|n| {
                    let mut c = guess(n);
                    if let Some(e) = cols.and_then(|t| t.get(n)).and_then(|v| v.as_table()) {
                        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).map(str::to_string);
                        if let Some(u) = s("unit") {
                            c.unit = u;
                        }
                        if let Some(l) = s("label") {
                            c.label = l;
                        }
                        if let Some(g) = s("group") {
                            c.group = g;
                        }
                        c.role = match s("role").as_deref() {
                            Some("index") => Role::Index,
                            Some("time") => Role::Time,
                            Some(_) => Role::Value,
                            None => c.role,
                        };
                        if let Some(sc) = s("scale") {
                            c.log = sc == "log";
                        }
                    }
                    c
                })
                .collect();
        } else {
            self.source = Source::Csv;
            let mut units = String::new();
            for c in &comments {
                let c = c.trim_start_matches('#').trim();
                if let Some(u) = c.strip_prefix("units:") {
                    units = u.trim().to_string();
                } else if let Some(f) = c.strip_prefix("format ") {
                    let mut parts = f.split(';').map(str::trim);
                    let mut head = parts.next().unwrap_or("").split_whitespace();
                    self.format = head.next().unwrap_or("").to_string();
                    self.version = head.next().and_then(|v| v.parse().ok()).unwrap_or(1);
                    self.case = parts
                        .find_map(|p| p.strip_prefix("case "))
                        .map(str::to_string);
                }
            }
            let known = units_v1(&units, &names);
            self.columns = names
                .iter()
                .map(|n| {
                    let mut c = guess(n);
                    if let Some((u, l)) = known.get(n)
                        && c.role == Role::Value
                    {
                        if !u.is_empty() {
                            c.unit = u.clone();
                        }
                        c.label = l.clone();
                        if l.contains("residual") {
                            c.group = "residual".into();
                            c.log = true;
                        } else if l.contains("iterations") {
                            c.group = "linear".into();
                        }
                    }
                    c
                })
                .collect();
        }
        if self.columns.iter().all(|c| c.role != Role::Index) {
            // `step,time,…`: the first column counts.
            if let Some(c) = self.columns.first_mut()
                && c.role == Role::Value
            {
                c.role = Role::Index;
            }
        }
        self.headed = true;
        self.read_rows(&text[consumed..]);
        Ok(())
    }

    fn read_rows(&mut self, text: &str) {
        let n = self.columns.len();
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let row: Vec<f64> = cells(l).map(number).collect();
            if row.len() == n {
                self.rows.push(row);
            } else if cells(l).next() == self.columns.first().map(|c| c.name.as_str()) {
                // A header row again (a restart appended one): skip it.
                continue;
            }
        }
    }

    /// (x, y) of column `y` against column `x`, leaving out rows where
    /// either is not finite.
    pub fn points(&self, x: usize, y: usize) -> Vec<[f64; 2]> {
        self.rows
            .iter()
            .filter_map(|r| {
                let (a, b) = (*r.get(x)?, *r.get(y)?);
                (a.is_finite() && b.is_finite()).then_some([a, b])
            })
            .collect()
    }

    pub fn summary(&self) -> Value {
        json!({
            "name": self.name,
            "file": self.path.file_name().map(|f| f.to_string_lossy().into_owned()),
            "source": self.source,
            "format": self.format,
            "version": self.version,
            "rows": self.rows.len(),
            "columns": self.columns,
        })
    }
}

// ----------------------------------------------------------- flow.log

/// A header row of the log: its names and units (`Time [s]` gives `Time`
/// in `s`). None when the line holds a number or too few names.
fn log_header(line: &str) -> Option<Vec<(String, String)>> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for w in words {
        if let Some(u) = w.strip_prefix('[').and_then(|u| u.strip_suffix(']')) {
            let last = out.last_mut()?;
            last.1 = u.to_string();
            continue;
        }
        if w.parse::<f64>().is_ok() || !w.chars().next()?.is_alphabetic() {
            return None;
        }
        out.push((w.to_string(), String::new()));
    }
    // Names used twice (`cell` after each extreme) get a number.
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (n, _) in out.iter_mut() {
        let k = seen.entry(n.clone()).or_insert(0);
        *k += 1;
        if *k > 1 {
            *n = format!("{n}_{k}");
        }
    }
    Some(out)
}

fn log_row(line: &str) -> Option<Vec<f64>> {
    let mut row = Vec::new();
    for w in line.split_whitespace() {
        let v = number(w);
        // `-` is a value not known yet (FoehnCraft's s/iter on the first
        // row): a gap in the line, not the end of the table.
        if v.is_nan() && !w.eq_ignore_ascii_case("nan") && w != "-" {
            return None;
        }
        row.push(v);
    }
    (!row.is_empty()).then_some(row)
}

/// The tables of a `flow.log` text: a header row followed by rows of as
/// many numbers; a repeated header continues its table, another header
/// starts (or continues) the table of its signature.
pub fn parse_log(path: &Path, text: &str) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut sigs: Vec<Vec<String>> = Vec::new();
    let mut current: Option<usize> = None;
    let mut pending: Option<Vec<(String, String)>> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty()
            || l.starts_with('%')
            || l.starts_with('*')
            || l.starts_with(['┌', '│', '└', '─', '├'])
        {
            continue;
        }
        if let Some(row) = log_row(l) {
            if let Some(h) = pending.take() {
                if h.len() == row.len() {
                    let sig: Vec<String> = h.iter().map(|(n, _)| n.clone()).collect();
                    current = Some(match sigs.iter().position(|s| *s == sig) {
                        Some(k) => k,
                        None => {
                            let first = sig[0].to_ascii_lowercase();
                            let name = if tables.is_empty() {
                                "log".to_string()
                            } else {
                                format!("log.{first}")
                            };
                            let mut t = Table::empty(name, path.to_path_buf(), Source::Log);
                            t.format = "flow.log".into();
                            t.columns = h
                                .iter()
                                .map(|(n, u)| {
                                    let mut c = guess(n);
                                    if !u.is_empty() {
                                        c.unit = u.clone();
                                    }
                                    c
                                })
                                .collect();
                            if t.columns.iter().all(|c| c.role != Role::Index)
                                && let Some(c) = t.columns.first_mut()
                            {
                                c.role = Role::Index;
                            }
                            t.headed = true;
                            sigs.push(sig);
                            tables.push(t);
                            tables.len() - 1
                        }
                    });
                } else {
                    current = None;
                }
            }
            if let Some(k) = current
                && tables[k].columns.len() == row.len()
            {
                tables[k].rows.push(row);
            }
            continue;
        }
        // A line of words is the header of the rows below; any other
        // line (a balance line between the rows) leaves the table as it is.
        pending = log_header(l);
    }
    tables
}

// ----------------------------------------------------------- runs

/// One run: its folder, label and tables.
#[derive(Clone, Debug, PartialEq)]
pub struct RunLog {
    /// `r1`, `r2`, … in the order opened; tools name runs by it.
    pub id: String,
    /// The legend's name (editable): the case, else the folder's name.
    pub label: String,
    pub folder: PathBuf,
    pub tables: Vec<Table>,
    /// Whether the tables come from the log (no table files yet).
    pub from_log: bool,
    /// Bytes of the log read, to read it again when it grew.
    log_len: u64,
    /// The run record, when the folder has one: it gives the residuals,
    /// steps and balance, followed line by line.
    pub jsonl: Option<crate::runjsonl::Jsonl>,
}

/// Whether a CSV file in a run folder is a table over iterations or steps
/// (not a profile along a line or a wall, not a histogram).
fn is_history(path: &Path) -> bool {
    let n = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    n.ends_with(".csv")
        && !n.starts_with("line_")
        && !n.starts_with("wall_")
        && !n.starts_with("spray_hist_")
        && n != "boundaries.csv"
}

/// Whether the record gives what a CSV table of this name holds
/// (`residuals_level1` of a grid study too).
fn covered(name: &str) -> bool {
    crate::runjsonl::TABLES
        .iter()
        .any(|t| name == *t || name.starts_with(&format!("{t}_")))
}

impl RunLog {
    /// The run folder of `path`: the folder itself, or the folder a file
    /// of the run lies in (any file of a run opens the whole run).
    pub fn folder_of(path: &Path) -> PathBuf {
        if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent().map(Path::to_path_buf).unwrap_or_default()
        }
    }

    /// Open a run: its output folder or any file in it (the first solve
    /// of its record).
    pub fn open(path: &Path, id: String) -> Result<RunLog, RunError> {
        RunLog::open_solve(path, id, 0)
    }

    /// Open solve `solve` (from 0) of a run: the record `run.jsonl` gives
    /// the residuals, steps and balance and the CSV tables the rest; with
    /// no record, the CSV tables, and `flow.log` while no table of
    /// residuals is there (the maintainer's card of 2026-12-08).
    pub fn open_solve(path: &Path, id: String, solve: usize) -> Result<RunLog, RunError> {
        if !path.exists() {
            return err(format!("{} does not exist", path.display()));
        }
        let folder = RunLog::folder_of(path);
        let mut run = RunLog {
            id,
            label: String::new(),
            folder: folder.clone(),
            tables: Vec::new(),
            from_log: false,
            log_len: 0,
            jsonl: None,
        };
        let record = folder.join(crate::runjsonl::RUN_JSONL);
        if record.is_file() {
            let mut j = crate::runjsonl::Jsonl::new(&record, solve);
            j.read(&mut run.tables)?;
            if j.headed {
                run.jsonl = Some(j);
            } else {
                run.tables.clear();
            }
        }
        {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
                .or_else(|e| err(format!("{}: {e}", folder.display())))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && is_history(p))
                .collect();
            files.sort();
            for f in files {
                // A CSV that is no table of numbers is left out quietly.
                if let Ok(t) = Table::read_csv(&f)
                    && t.columns.len() >= 2
                    && (t.source == Source::Toml || t.format.starts_with("foehncraft-"))
                    && !(run.jsonl.is_some() && covered(&t.name))
                {
                    run.tables.push(t);
                }
            }
        }
        // The log when there is no record and no table of residuals yet (a
        // steady run writes residuals.csv at its end).
        let log = folder.join(FLOW_LOG);
        let wants_log = run.jsonl.is_none()
            && !run
                .tables
                .iter()
                .any(|t| t.name.starts_with("residuals") || t.name.starts_with("history"));
        if wants_log && log.is_file() {
            run.read_log(&log)?;
        }
        // A record without rows yet (a run that just began) opens empty
        // and fills while it is followed.
        if run.tables.is_empty() && run.jsonl.is_none() {
            return err(format!(
                "{}: no run.jsonl, no FoehnCraft tables (CSV with a format header) and no table in flow.log",
                folder.display()
            ));
        }
        if let Some(j) = &run.jsonl
            && solve > 0
            && solve >= j.solves
        {
            return err(format!("{}: no solve {}", record.display(), solve + 1));
        }
        let case = run
            .jsonl
            .as_ref()
            .and_then(|j| j.case.clone())
            .or_else(|| run.tables.iter().find_map(|t| t.case.clone()));
        run.label = case.unwrap_or_else(|| {
            folder
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| run.id.clone())
        });
        if run.solves() > 1 {
            run.label = format!("{} · solve {}", run.label, solve + 1);
        }
        Ok(run)
    }

    /// A run made of tables already read (tests, tables from elsewhere).
    pub fn open_tables(id: &str, label: &str, tables: Vec<Table>) -> RunLog {
        RunLog {
            id: id.to_string(),
            label: label.to_string(),
            folder: PathBuf::new(),
            from_log: tables.iter().any(|t| t.source == Source::Log),
            tables,
            log_len: 0,
            jsonl: None,
        }
    }

    fn read_log(&mut self, path: &Path) -> Result<(), RunError> {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if len > MAX_FILE {
            return err(format!("{}: too large", path.display()));
        }
        let text = std::fs::read(path).or_else(|e| err(format!("{}: {e}", path.display())))?;
        let text = String::from_utf8_lossy(&text);
        self.tables.retain(|t| t.source != Source::Log);
        let logs = parse_log(path, &text);
        self.from_log = !logs.is_empty();
        self.tables.extend(logs);
        self.log_len = len;
        Ok(())
    }

    /// Read what the run appended; the number of new rows. A table file
    /// that appears (residuals.csv at the end of a steady run) replaces
    /// the log's tables.
    pub fn refresh(&mut self) -> usize {
        let mut n = 0;
        if let Some(j) = self.jsonl.as_mut() {
            n += j.read(&mut self.tables).unwrap_or(0);
        }
        for t in self.tables.iter_mut() {
            n += t.refresh().unwrap_or(0);
        }
        if self.from_log {
            let log = self.folder.join(FLOW_LOG);
            let len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
            let have_csv = std::fs::read_dir(&self.folder)
                .map(|d| {
                    d.filter_map(|e| e.ok()).any(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        n.starts_with("residuals") && n.ends_with(".csv")
                    })
                })
                .unwrap_or(false);
            if have_csv
                && let Ok(fresh) = RunLog::open(&self.folder, self.id.clone())
                && !fresh.from_log
            {
                let label = std::mem::take(&mut self.label);
                let rows: usize = fresh.tables.iter().map(|t| t.rows.len()).sum();
                *self = fresh;
                self.label = label;
                return rows;
            }
            if len != self.log_len {
                let before: usize = self.tables.iter().map(|t| t.rows.len()).sum();
                if self.read_log(&log).is_ok() {
                    let after: usize = self.tables.iter().map(|t| t.rows.len()).sum();
                    n += after.saturating_sub(before);
                }
            }
        }
        n
    }

    /// The solves of the run's record (1 without a record).
    pub fn solves(&self) -> usize {
        self.jsonl.as_ref().map_or(1, |j| j.solves.max(1))
    }

    /// The solve of the record this run shows (0 without a record).
    pub fn solve(&self) -> usize {
        self.jsonl.as_ref().map_or(0, |j| j.solve)
    }

    /// The table named `name`.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// The first table holding column `column` (in `table` when given).
    pub fn find(&self, column: &str, table: Option<&str>) -> Option<(&Table, usize)> {
        self.tables
            .iter()
            .filter(|t| table.is_none_or(|n| t.name == n))
            .find_map(|t| t.column(column).map(|c| (t, c)))
    }

    pub fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "label": self.label,
            "folder": self.folder,
            "from_log": self.from_log,
            "record": self.jsonl.as_ref().map(|j| j.path.clone()),
            "solve": self.solve() + 1,
            "solves": self.solves(),
            "tables": self.tables.iter().map(Table::summary).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("murmel-runlog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const V2: &str = "# format = \"foehncraft-monitors\"\n# version = 2\n# case = \"heat_sink\"\n#\n# [columns]\n# iteration = { role = \"index\" }\n# shaft_torque = { unit = \"N m\", label = \"torque about z\", group = \"monitor\" }\n# \"base.heat\" = { unit = \"W\", group = \"monitor\" }\n## a comment\niteration,shaft_torque,base.heat\n1,1.5e-2,45.2\n2,1.6e-2,45.3\n";

    #[test]
    fn reads_the_toml_header() {
        let d = dir("v2");
        let p = d.join("monitors.csv");
        std::fs::write(&p, V2).unwrap();
        let t = Table::read_csv(&p).unwrap();
        assert_eq!(t.source, Source::Toml);
        assert_eq!(t.format, "foehncraft-monitors");
        assert_eq!(t.case.as_deref(), Some("heat_sink"));
        assert_eq!(t.columns[0].role, Role::Index);
        assert_eq!(t.columns[1].unit, "N m");
        assert_eq!(t.columns[1].label, "torque about z");
        assert_eq!(t.columns[2].name, "base.heat");
        assert_eq!(t.columns[2].unit, "W");
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1][1], 1.6e-2);
    }

    #[test]
    fn reads_version_one_units() {
        let d = dir("v1");
        let p = d.join("residuals.csv");
        std::fs::write(
            &p,
            "# format foehncraft-residuals 1; Foehncraft 1.7.0; case cavity\n# units: iteration -, u v w - (scaled residual), p - (scaled residual), bicgstab_u - (iterations)\niteration,u,v,w,p,bicgstab_u\n1,1,1,0,1,3\n2,0.5,0.4,0,0.6,2\n",
        )
        .unwrap();
        let t = Table::read_csv(&p).unwrap();
        assert_eq!(t.source, Source::Csv);
        assert_eq!(t.case.as_deref(), Some("cavity"));
        assert_eq!(t.columns[1].group, "residual");
        assert!(t.columns[1].log);
        assert_eq!(t.columns[5].group, "linear");
        assert_eq!(t.columns[0].role, Role::Index);
        assert_eq!(t.rows.len(), 2);
    }

    #[test]
    fn follows_appended_rows_and_a_cut_line() {
        let d = dir("tail");
        let p = d.join("monitors.csv");
        std::fs::write(&p, V2).unwrap();
        let mut t = Table::read_csv(&p).unwrap();
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"3,1.7e-2,45.4\n4,1.8").unwrap();
        assert_eq!(t.refresh().unwrap(), 1);
        f.write_all(b"e-2,45.5\n").unwrap();
        assert_eq!(t.refresh().unwrap(), 1);
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.rows[3][1], 1.8e-2);
        // A restart that rewrote a shorter file is read again.
        std::fs::write(&p, V2).unwrap();
        t.refresh().unwrap();
        assert_eq!(t.rows.len(), 2);
    }

    const LOG: &str = "%FOEHN-I-CASE, read cavity.toml\n****************\n*  Mesh  *\n****************\n    Iter       ResU      ResV      ResM           Ux        Umax     cell     Pmin     cell\n       1   1.00e+00  1.00e+00  1.00e+00   0.0000e+00   1.0e+00     12   -1.0e+00     40\n       2   5.00e-01  4.00e-01  6.00e-01   1.0000e-02   1.0e+00     12   -1.1e+00     40\n%FOEHN-W-SIMPLEC, something\n    Iter       ResU      ResV      ResM           Ux        Umax     cell     Pmin     cell\n       3   2.50e-01  2.00e-01  3.00e-01   2.0000e-02   1.0e+00     12   -1.2e+00     41\n    Step    Time [s]   Dt [s] Cour.       ResU\n       1   1.0e-03   1.0e-03  0.2   1.0e-02\n";

    #[test]
    fn parses_the_log_tables() {
        let ts = parse_log(Path::new("flow.log"), LOG);
        assert_eq!(ts.len(), 2);
        let t = &ts[0];
        assert_eq!(t.name, "log");
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.columns[1].name, "ResU");
        assert!(t.columns[1].log);
        assert_eq!(t.columns[8].name, "cell_2");
        let s = &ts[1];
        assert_eq!(s.name, "log.step");
        assert_eq!(s.columns[1].name, "Time");
        assert_eq!(s.columns[1].unit, "s");
        assert_eq!(s.columns[1].role, Role::Time);
        assert_eq!(s.rows.len(), 1);
    }

    /// Invariant: a `-` in a row (FoehnCraft's s/iter, not known on the
    /// first row) is a gap, not the end of the table. Breaks if the first
    /// row of such a log drops the whole table.
    #[test]
    fn a_dash_in_a_row_is_a_gap() {
        let log = "    Iter      ResM      s/iter\n       1  1.00E+00           -\n       2  5.00E-01    2.0E-03\n";
        let ts = parse_log(Path::new("flow.log"), log);
        assert_eq!(ts.len(), 1);
        assert_eq!(ts[0].rows.len(), 2);
        assert!(ts[0].rows[0][2].is_nan());
        assert_eq!(ts[0].rows[1][2], 2.0e-3);
    }

    fn fixture(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/runs")
            .join(rel)
    }

    #[test]
    fn reads_foehncraft_tables_and_log() {
        // Invariant: the tables FoehnCraft 1.7.0 writes (version 1) read
        // with their units and groups, and its flow.log gives the same
        // residuals at the printed digits. Broken by a change of the
        // units line's grammar (a semicolon list, a label that names
        // several parts) or of the log's table rows (a balance line
        // between rows); the hand-written tests do not have those.
        let r = RunLog::open(&fixture("cavity-32"), "r1".into()).unwrap();
        assert!(!r.from_log);
        let t = r.table("residuals").unwrap();
        assert_eq!(t.case.as_deref(), Some("cavity_re100"));
        let mx = t.column("momentum_x").unwrap();
        assert_eq!(t.columns[mx].group, "residual");
        assert!(t.columns[mx].log);
        assert_eq!(t.columns[t.column("cg").unwrap()].group, "linear");
        assert_eq!(t.columns[0].label, "");
        assert_eq!(t.rows.len(), 120);
        let h = Table::read_csv(&fixture("cavity-transient/history.csv")).unwrap();
        assert_eq!(h.columns[h.time_column().unwrap()].unit, "s");
        assert_eq!(
            h.columns[h.column("cfl").unwrap()].label,
            "largest Courant number"
        );
        assert_eq!(h.columns[h.column("continuity").unwrap()].group, "residual");
        let f = Table::read_csv(&fixture("cavity-transient/forces.csv")).unwrap();
        assert!(f.time_column().is_some());
        // The log alone: every logged iteration, and step rows across the
        // balance lines between them.
        let l = RunLog::open(&fixture("log-only"), "r2".into()).unwrap();
        assert!(l.from_log);
        let lt = l.table("log").unwrap();
        let (ix, ru) = (lt.column("Iter").unwrap(), lt.column("ResU").unwrap());
        let csv = &t.rows;
        for row in &lt.rows {
            let it = row[ix] as usize;
            let want = csv[it - 1][mx];
            assert!(
                (row[ru] - want).abs() <= want.abs() * 6e-3 + 1e-12,
                "iteration {it}"
            );
        }
        assert!(lt.rows.len() >= 12);
        // Its log, read as text (opening the file opens the whole run,
        // whose history.csv comes first).
        let lp = fixture("cavity-transient/flow.log");
        let tables = parse_log(&lp, &std::fs::read_to_string(&lp).unwrap());
        let st = tables.iter().find(|t| t.columns[0].name == "Step").unwrap();
        // This run logs its first step only (log_every); the step box,
        // its outer table and the balance line around it are no rows.
        assert_eq!(st.rows.len(), 1);
        assert_eq!(st.columns[st.time_column().unwrap()].unit, "s");
        let rm = st.column("ResM").unwrap();
        let hc = h.column("continuity").unwrap();
        assert!((st.rows[0][rm] - h.rows[0][hc]).abs() < 6e-3 * h.rows[0][hc]);
    }

    /// Invariant: a folder with run.jsonl takes its residuals, steps and
    /// balance from the record and the other tables from the CSVs, and
    /// any file of the run opens the whole run (the cards of 2026-12-08).
    /// Breaks if the record is skipped, the CSV history is read twice, or
    /// a picked file opens only itself; the jsonl unit tests use written
    /// records, this one FoehnCraft's own.
    #[test]
    fn a_record_comes_first_and_any_file_opens_the_run() {
        for pick in [
            "cavity-transient",
            "cavity-transient/forces.csv",
            "cavity-transient/flow.log",
        ] {
            let r = RunLog::open(&fixture(pick), "r1".into()).unwrap();
            assert_eq!(r.folder, fixture("cavity-transient"), "{pick}");
            assert!(r.jsonl.is_some() && !r.from_log, "{pick}");
            let names: Vec<&str> = r.tables.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(
                names.iter().filter(|n| **n == "history").count(),
                1,
                "{pick}"
            );
            assert!(
                names.contains(&"forces") && names.contains(&"balance"),
                "{pick}"
            );
            let h = r.table("history").unwrap();
            assert_eq!(h.source, Source::Jsonl);
            // Every step, where the log has only the first.
            assert_eq!(h.rows.len(), 40);
            assert_eq!(r.table("balance").unwrap().rows.len(), 40);
            assert_eq!(r.label, "cavity_re100_transient");
        }
        // Its numbers are those of history.csv.
        let csv = Table::read_csv(&fixture("cavity-transient/history.csv")).unwrap();
        let r = RunLog::open(&fixture("cavity-transient"), "r1".into()).unwrap();
        let h = r.table("history").unwrap();
        for name in ["time", "cfl", "continuity", "cg"] {
            let (a, b) = (h.column(name).unwrap(), csv.column(name).unwrap());
            for (x, y) in h.rows.iter().zip(&csv.rows) {
                assert!((x[a] - y[b]).abs() <= y[b].abs() * 1e-12, "{name}");
            }
        }
        // A grid study: three solves, each a run of its own.
        let first = RunLog::open(&fixture("couette-levels/run.jsonl"), "r2".into()).unwrap();
        assert_eq!(first.solves(), 3);
        assert_eq!(first.label, "taylor_couette_mrf · solve 1");
        let third = RunLog::open_solve(&fixture("couette-levels"), "r3".into(), 2).unwrap();
        assert_eq!(third.label, "taylor_couette_mrf · solve 3");
        assert_eq!(third.table("residuals").unwrap().rows.len(), 80);
        let log = third.table("log").unwrap();
        let tq = log.column("Torque rotor").unwrap();
        assert_eq!(log.columns[tq].unit, "N m");
        assert!(log.rows.iter().all(|r| r[tq].is_finite()));
        assert!(RunLog::open_solve(&fixture("couette-levels"), "r4".into(), 3).is_err());
    }

    #[test]
    fn a_folder_without_tables_reads_its_log() {
        let d = dir("log");
        std::fs::write(d.join(FLOW_LOG), LOG).unwrap();
        let r = RunLog::open(&d, "r1".into()).unwrap();
        assert!(r.from_log);
        assert_eq!(r.tables.len(), 2);
        let (t, c) = r.find("ResM", None).unwrap();
        assert_eq!(t.points(0, c).len(), 3);
        // The table file appears: it replaces the log.
        std::fs::write(
            d.join("residuals.csv"),
            "# format = \"foehncraft-residuals\"\n# version = 2\n# [columns]\n# iteration = { role = \"index\" }\n# ResM = { unit = \"-\", group = \"residual\", scale = \"log\" }\niteration,ResM\n1,1\n2,0.5\n3,0.3\n4,0.2\n",
        )
        .unwrap();
        let mut r = r;
        r.label = "mine".into();
        assert_eq!(r.refresh(), 4);
        assert!(!r.from_log);
        assert_eq!(r.label, "mine");
    }
}
