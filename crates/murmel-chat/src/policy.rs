//! What an assistant may do without asking (the maintainer's cards of
//! 2026-12-09, "five kinds" and "session folder"): every call is judged
//! one of five kinds, and each kind runs, asks or is refused. The rules
//! you set with "Allow always" are kept in `murmel-agents.toml` beside the
//! session, outside every folder the assistant may write.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The file of your rules, beside the session file.
pub const RULES_FILE: &str = "murmel-agents.toml";

/// The subfolders of the project folder the assistant may write in.
pub const WRITE_FOLDERS: &[&str] = &["exports", "meshes", "runs", "scripts", "cases"];

/// What a call does, for the approval.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Looks: views, colours, clips, slices, probes, reading results.
    Look,
    /// Writes a new file inside the write folders.
    Write,
    /// Overwrites a file, closes or replaces what is open, changes
    /// settings or edits patches.
    Overwrite,
    /// Starts a long job: a mesh build, a solver run, a movie.
    Long,
    /// Runs a Python script or installs packages: always asks (the
    /// maintainer's card of 2026-12-23), or, for scripts in the fence,
    /// once a chat ([`crate::python`]).
    Python,
    /// Names a path outside the folders the assistant may use.
    Outside,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Look,
        Kind::Write,
        Kind::Overwrite,
        Kind::Long,
        Kind::Python,
        Kind::Outside,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Look => "look",
            Kind::Write => "write",
            Kind::Overwrite => "overwrite",
            Kind::Long => "long",
            Kind::Python => "python",
            Kind::Outside => "outside",
        }
    }

    /// The rule a kind starts with.
    pub fn default_rule(self) -> Rule {
        match self {
            Kind::Look | Kind::Write => Rule::Allow,
            Kind::Overwrite | Kind::Long | Kind::Python | Kind::Outside => Rule::Ask,
        }
    }
}

/// What happens to a call of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Allow,
    Ask,
    Refuse,
}

/// Your rules: the kinds you changed. A call that reads outside your
/// folders asks (the maintainer's card of 2026-12-09) or, with
/// `outside = "refuse"`, is refused; it never runs without asking,
/// whatever the file says. A write outside is always refused. A Python
/// script asks in each chat in the same way: a file that came with a
/// project never lets scripts run unseen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub kinds: BTreeMap<Kind, Rule>,
    /// Folders and files beside the project that the programs may read
    /// (the maintainer's request of 2026-12-09): never written.
    #[serde(default)]
    pub read: Vec<Readable>,
}

/// A folder or a file the programs may read beside the project folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readable {
    pub path: PathBuf,
    /// A single file (else a folder and all below it).
    pub file: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct ReadFile {
    #[serde(default)]
    folders: Vec<String>,
    #[serde(default)]
    files: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct RulesFile {
    #[serde(default)]
    actions: BTreeMap<String, Rule>,
    #[serde(default)]
    read: ReadFile,
}

impl Rules {
    pub fn rule(&self, kind: Kind) -> Rule {
        let rule = self
            .kinds
            .get(&kind)
            .copied()
            .unwrap_or_else(|| kind.default_rule());
        if matches!(kind, Kind::Outside | Kind::Python) && rule == Rule::Allow {
            return Rule::Ask;
        }
        rule
    }

    /// Read `murmel-agents.toml` in `dir`; a missing file is no rule, a
    /// broken one an error with the reason.
    pub fn read(dir: &Path) -> Result<Rules, String> {
        let path = dir.join(RULES_FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Rules::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let f: RulesFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut kinds = BTreeMap::new();
        for (k, r) in f.actions {
            let kind = Kind::ALL
                .into_iter()
                .find(|x| x.id() == k)
                .ok_or_else(|| format!("{}: no kind {k}", path.display()))?;
            kinds.insert(kind, r);
        }
        let mut read = Vec::new();
        for (list, file) in [(&f.read.folders, false), (&f.read.files, true)] {
            for p in list {
                let entry = PathBuf::from(p);
                if !entry.is_absolute() {
                    return Err(format!(
                        "{}: read {} must be an absolute path, not {p}",
                        path.display(),
                        if file { "file" } else { "folder" }
                    ));
                }
                if !read.iter().any(|r: &Readable| r.path == entry) {
                    read.push(Readable { path: entry, file });
                }
            }
        }
        Ok(Rules { kinds, read })
    }

    /// Let the programs read `path` too (a file or a folder, taken from
    /// the disk); false when it is in the list already.
    pub fn allow_read(&mut self, path: &Path) -> Result<bool, String> {
        let path = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = path.is_file();
        if !file && !path.is_dir() {
            return Err(format!("{} is neither a file nor a folder", path.display()));
        }
        if self.read.iter().any(|r| r.path == path) {
            return Ok(false);
        }
        self.read.push(Readable { path, file });
        Ok(true)
    }

    /// Take `path` out of the list; whether it was in it.
    pub fn forget_read(&mut self, path: &Path) -> bool {
        let n = self.read.len();
        self.read.retain(|r| r.path != path);
        self.read.len() != n
    }

    /// The paths of the list, for the judge.
    pub fn read_paths(&self) -> Vec<PathBuf> {
        self.read.iter().map(|r| r.path.clone()).collect()
    }

    /// Write the rules to `murmel-agents.toml` in `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), String> {
        let f = RulesFile {
            actions: self
                .kinds
                .iter()
                .map(|(k, r)| (k.id().to_string(), *r))
                .collect(),
            read: ReadFile {
                folders: self
                    .read
                    .iter()
                    .filter(|r| !r.file)
                    .map(|r| r.path.display().to_string())
                    .collect(),
                files: self
                    .read
                    .iter()
                    .filter(|r| r.file)
                    .map(|r| r.path.display().to_string())
                    .collect(),
            },
        };
        let body = toml::to_string(&f).map_err(|e| e.to_string())?;
        let text = format!(
            "# What the chat may do without asking (look, write, overwrite, long,\n\
             # python, outside):\n\
             # allow, ask or refuse. Written by \"Always allow\". outside: reading a path\n\
             # outside your folders asks (or refuse); writing there is always refused.\n\
             # python: a script asks in each chat (or refuse).\n\
             # [read]: folders and files beside the project that the programs may read\n\
             # (never write); added with Add folder / Add file in the chat.\n{body}"
        );
        let path = dir.join(RULES_FILE);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The folders an assistant may use: it reads below `home` and writes
/// only in its subfolders [`WRITE_FOLDERS`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roots {
    /// The project folder (the session file's folder); `None` until a
    /// session is saved or a mesh opened.
    pub home: Option<PathBuf>,
    /// More folders and files the programs may read (not write).
    pub extra: Vec<PathBuf>,
}

/// A path judged against the roots.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Inside, made absolute.
    Inside(PathBuf),
    /// A path to read that is outside your folders, made absolute, and
    /// why: you can allow it on a card.
    Elsewhere(PathBuf, String),
    Outside(String),
}

/// `p` with `.` and `..` folded, without touching the disk.
fn fold(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// `p` with its links followed, as far as it exists.
pub(crate) fn real(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = p;
    loop {
        if let Ok(r) = at.canonicalize() {
            return rest.iter().rev().fold(r, |a: PathBuf, n| a.join(n));
        }
        match (at.parent(), at.file_name()) {
            (Some(up), Some(n)) => {
                rest.push(n.to_os_string());
                at = up;
            }
            _ => return p.to_path_buf(),
        }
    }
}

impl Roots {
    pub fn write_dirs(&self) -> Vec<PathBuf> {
        self.home
            .iter()
            .flat_map(|h| WRITE_FOLDERS.iter().map(move |f| h.join(f)))
            .collect()
    }

    /// A path the call reads: relative ones are taken from the project
    /// folder.
    pub fn read(&self, p: &str) -> Place {
        let Some(home) = &self.home else {
            return Place::Outside("no project folder yet: save the session first".into());
        };
        let abs = fold(&home.join(p));
        if abs.starts_with(home) || self.extra.iter().any(|e| abs.starts_with(e)) {
            Place::Inside(abs)
        } else {
            let why = format!(
                "{} is outside {} and not in the list of readable folders and files",
                abs.display(),
                home.display()
            );
            Place::Elsewhere(abs, why)
        }
    }

    /// A path the call writes: a bare file name goes into `exports`.
    pub fn write(&self, p: &str) -> Place {
        let Some(home) = &self.home else {
            return Place::Outside("no project folder yet: save the session first".into());
        };
        let rel = Path::new(p);
        let abs = if rel.is_relative() && rel.components().count() == 1 {
            home.join("exports").join(rel)
        } else {
            fold(&home.join(rel))
        };
        let dirs = self.write_dirs();
        if dirs.iter().any(|d| abs.starts_with(d)) {
            // a script may have made a link that leads out
            let to = real(&abs);
            if !dirs.iter().any(|d| to.starts_with(real(d))) {
                return Place::Outside(format!(
                    "{} is a link that leads out of the project, to {}",
                    abs.display(),
                    to.display()
                ));
            }
            Place::Inside(abs)
        } else {
            Place::Outside(format!(
                "{} is outside the folders it may write ({})",
                abs.display(),
                WRITE_FOLDERS.join(", ")
            ))
        }
    }
}

/// What a tool is, for the judge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub schema: Value,
    /// The kind of every call, before its paths are looked at.
    pub kind: Option<Kind>,
    /// Input fields that name files the call writes.
    pub writes: Vec<String>,
    /// Input fields that name files or folders the call reads.
    pub reads: Vec<String>,
    /// One of the tools a model is given at once; the others it finds
    /// with `tools_search` (the maintainer's card of 2026-12-09).
    pub core: bool,
}

/// A call judged: its kind, why, and its input with the paths made
/// absolute inside the roots.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub kind: Kind,
    pub why: String,
    pub input: Value,
    /// Paths the call reads outside your folders, when that is all that
    /// is outside: you may allow them on a card. Empty when the call is
    /// inside, or outside for good (a write, no project folder).
    pub ask_read: Vec<PathBuf>,
}

/// Judge a call of `tool` with `input`: a path outside the roots makes it
/// `Outside`; a file it would write that exists makes it `Overwrite`;
/// otherwise the tool's own kind (a tool that writes files is `Write`).
pub fn judge(tool: &ToolInfo, input: &Value, roots: &Roots) -> Judged {
    let mut input = input.clone();
    let mut kind = tool.kind.unwrap_or(if tool.writes.is_empty() {
        Kind::Look
    } else {
        Kind::Write
    });
    let mut why = String::new();
    let mut ask_read = Vec::new();
    let mut never = false;
    let fields = tool
        .reads
        .iter()
        .map(|f| (f, false))
        .chain(tool.writes.iter().map(|f| (f, true)));
    for (field, writes) in fields {
        let Some(o) = input.as_object_mut() else {
            break;
        };
        let Some(v) = o.get_mut(field.as_str()) else {
            continue;
        };
        let paths: Vec<&mut Value> = match v {
            Value::String(_) => vec![v],
            Value::Array(a) => a.iter_mut().filter(|x| x.is_string()).collect(),
            _ => continue,
        };
        for v in paths {
            let p = v.as_str().unwrap_or_default().to_string();
            let place = if writes {
                roots.write(&p)
            } else {
                roots.read(&p)
            };
            match place {
                Place::Inside(abs) => {
                    if writes && abs.exists() && kind < Kind::Overwrite {
                        kind = Kind::Overwrite;
                        why = format!("it would overwrite {}", abs.display());
                    }
                    *v = Value::String(abs.display().to_string());
                }
                Place::Elsewhere(abs, _) => {
                    *v = Value::String(abs.display().to_string());
                    if !ask_read.contains(&abs) {
                        ask_read.push(abs);
                    }
                }
                Place::Outside(reason) => {
                    kind = Kind::Outside;
                    why = reason;
                    never = true;
                }
            }
        }
    }
    if why.is_empty() {
        why = match kind {
            Kind::Look => "it only changes the view or reads".into(),
            Kind::Write => "it writes a new file in the project".into(),
            Kind::Overwrite => "it changes or replaces what you have open".into(),
            Kind::Long => "it starts a long job".into(),
            Kind::Python => "it runs Python".into(),
            Kind::Outside => "it reaches outside your folders".into(),
        };
    }
    if never {
        ask_read.clear();
    } else if !ask_read.is_empty() {
        // one question covers the call: what it is, and what it reads
        let names = ask_read
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        why = match kind {
            Kind::Look | Kind::Write => format!("it reads {names}, outside your folders"),
            _ => format!("{why}, and it reads {names}, outside your folders"),
        };
        kind = Kind::Outside;
    }
    Judged {
        kind,
        why,
        input,
        ask_read,
    }
}

/// The kind of a MurmelCraft tool, where its files alone do not tell:
/// what replaces or closes what you have open and what changes your
/// settings asks first, as do long jobs (the maintainer's card of
/// 2026-12-09). Read-only tools are told by the registry (MurmelCraft's
/// window) or by `readOnlyHint` (the standalone window).
pub fn murmel_kind(id: &str) -> Option<Kind> {
    match id {
        "mesh.close" | "session.load" | "recent.clear" | "search.clear_history" => {
            Some(Kind::Overwrite)
        }
        "patch.rename" | "patch.set_role" | "patch.merge" | "patch.clear" | "patch.rest"
        | "patch.load" | "patch.undo" => Some(Kind::Overwrite),
        "export.movie" | "blocks.make" | "field.foehn_derive" => Some(Kind::Long),
        _ if id.starts_with("settings.") => Some(Kind::Overwrite),
        _ => None,
    }
}

/// MurmelCraft's tools that a model of the built-in loop gets at once;
/// it finds the others with tool search (the maintainer's card of
/// 2026-12-09: a core set plus search). A test in murmel-tools checks
/// each names a tool.
pub const MURMEL_CORE: &[&str] = &[
    "mesh.open",
    "mesh.info",
    "session.save",
    "session.load",
    "view.fit",
    "view.standard",
    "view.rotate",
    "view.zoom",
    "view.screenshot",
    "display.color_by",
    "display.render_mode",
    "display.visibility",
    "display.threshold",
    "field.list",
    "field.style",
    "clip.set",
    "clip.clear",
    "slice.set",
    "slice.clear",
    "iso.set",
    "arrows.set",
    "stream.set",
    "select.item",
    "inspect.quality",
    "export.image",
    "runs.open",
    "journal.undo",
    "help.get",
];

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("murmel-chat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Invariant: reads stay below the project folder, writes go only to
    /// the write folders (a bare name to exports), and `..` cannot
    /// climb out. Breaks when the check compares text before folding
    /// `..`, or a bare name lands beside the session file.
    #[test]
    fn paths_stay_in_the_project() {
        let home = PathBuf::from("/p/case");
        let r = Roots {
            home: Some(home.clone()),
            ..Default::default()
        };
        assert_eq!(
            r.read("mesh.vtkhdf"),
            Place::Inside(home.join("mesh.vtkhdf"))
        );
        assert!(matches!(r.read("../other/x"), Place::Elsewhere(..)));
        assert!(matches!(r.read("/etc/passwd"), Place::Elsewhere(..)));
        assert_eq!(r.write("a.png"), Place::Inside(home.join("exports/a.png")));
        assert_eq!(
            r.write("runs/r1/x.csv"),
            Place::Inside(home.join("runs/r1/x.csv"))
        );
        assert_eq!(
            r.write("case.toml"),
            Place::Inside(home.join("exports/case.toml"))
        );
        assert!(matches!(r.write("sub/case.toml"), Place::Outside(_)));
        assert!(matches!(r.write("exports/../../x"), Place::Outside(_)));
        assert!(matches!(Roots::default().read("x"), Place::Outside(_)));
    }

    /// Invariant: a call is judged by its paths first (outside refuses,
    /// an existing output overwrites) and its tool's kind second, and its
    /// paths come back absolute. Breaks when an existing file is written
    /// over without a question or a relative path reaches the tool as
    /// typed.
    #[test]
    fn calls_are_judged_by_their_paths() {
        let home = scratch("judge");
        std::fs::create_dir_all(home.join("exports")).unwrap();
        std::fs::write(home.join("exports/old.png"), b"x").unwrap();
        let roots = Roots {
            home: Some(home.clone()),
            ..Default::default()
        };
        let shot = ToolInfo {
            name: "export.image".into(),
            writes: vec!["path".into()],
            ..Default::default()
        };
        let j = judge(&shot, &json!({"path": "new.png"}), &roots);
        assert_eq!(j.kind, Kind::Write);
        assert_eq!(
            j.input["path"],
            home.join("exports").join("new.png").display().to_string()
        );
        assert_eq!(
            judge(&shot, &json!({"path": "old.png"}), &roots).kind,
            Kind::Overwrite
        );
        assert_eq!(
            judge(&shot, &json!({"path": "/tmp/x.png"}), &roots).kind,
            Kind::Outside
        );
        let open = ToolInfo {
            name: "mesh.open".into(),
            reads: vec!["path".into()],
            kind: Some(Kind::Overwrite),
            ..Default::default()
        };
        let j = judge(&open, &json!({"path": "m.vtu"}), &roots);
        assert_eq!(j.kind, Kind::Overwrite);
        assert!(j.ask_read.is_empty());
        // a read outside your folders can be allowed on a card, and the
        // question says what the call is besides; a write outside cannot
        let far = if cfg!(windows) {
            r"C:\elsewhere\m.vtu"
        } else {
            "/elsewhere/m.vtu"
        };
        let j = judge(&open, &json!({"path": far}), &roots);
        assert_eq!(j.kind, Kind::Outside);
        assert_eq!(j.ask_read, vec![PathBuf::from(far)]);
        assert!(j.why.contains("replaces what you have open"), "{}", j.why);
        assert!(j.why.contains(far), "{}", j.why);
        let copy = ToolInfo {
            name: "mesh.copy".into(),
            reads: vec!["from".into()],
            writes: vec!["path".into()],
            ..Default::default()
        };
        let j = judge(
            &copy,
            &json!({"from": "/elsewhere/m.vtu", "path": "/tmp/x.vtu"}),
            &roots,
        );
        assert_eq!(j.kind, Kind::Outside);
        assert!(j.ask_read.is_empty(), "a write outside is never asked");
        let none = judge(
            &open,
            &json!({"path": "/elsewhere/m.vtu"}),
            &Roots::default(),
        );
        assert!(none.ask_read.is_empty(), "no project folder: refused");
        let fit = ToolInfo::default();
        assert_eq!(judge(&fit, &json!({}), &roots).kind, Kind::Look);
    }

    /// Invariant: "Allow always" survives in murmel-agents.toml, a kind
    /// left out keeps its default, and outside asks even when the file
    /// allows it (it never runs unasked) and is refused when the file
    /// says so. Breaks when the file's names drift from `Kind::id` or
    /// the outside guard lets the file allow it.
    #[test]
    fn rules_round_trip_and_outside_never_runs_unasked() {
        let dir = scratch("rules");
        assert_eq!(Rules::read(&dir).unwrap(), Rules::default());
        let mut r = Rules::default();
        r.kinds.insert(Kind::Long, Rule::Allow);
        r.write(&dir).unwrap();
        let back = Rules::read(&dir).unwrap();
        assert_eq!(back.rule(Kind::Long), Rule::Allow);
        assert_eq!(back.rule(Kind::Overwrite), Rule::Ask);
        std::fs::write(dir.join(RULES_FILE), "[actions]\noutside = \"allow\"\n").unwrap();
        assert_eq!(Rules::read(&dir).unwrap().rule(Kind::Outside), Rule::Ask);
        assert_eq!(Rules::default().rule(Kind::Outside), Rule::Ask);
        std::fs::write(dir.join(RULES_FILE), "[actions]\noutside = \"refuse\"\n").unwrap();
        assert_eq!(Rules::read(&dir).unwrap().rule(Kind::Outside), Rule::Refuse);
        std::fs::write(dir.join(RULES_FILE), "[actions]\nsometimes = \"allow\"\n").unwrap();
        assert!(Rules::read(&dir).is_err());
    }

    /// Invariant: the folders and files you add are kept in
    /// murmel-agents.toml beside the rules, each once, are read from then
    /// on (a folder with all below it, a file alone) and never written;
    /// removing one closes it again. Breaks when a file opens its whole
    /// folder, a listed folder becomes writable, or the list is lost when
    /// "Allow always" rewrites the file.
    #[test]
    fn readable_folders_and_files_are_kept_and_only_read() {
        let dir = scratch("read-list");
        let lib = scratch("read-list-lib");
        std::fs::create_dir_all(lib.join("parts")).unwrap();
        std::fs::write(lib.join("parts/a.stl"), b"x").unwrap();
        let one = scratch("read-list-one");
        std::fs::write(one.join("wing.stl"), b"x").unwrap();
        std::fs::write(one.join("other.stl"), b"x").unwrap();

        let mut r = Rules::default();
        assert!(r.allow_read(&lib).unwrap());
        assert!(!r.allow_read(&lib).unwrap());
        assert!(r.allow_read(&one.join("wing.stl")).unwrap());
        assert!(r.allow_read(&one.join("gone.stl")).is_err());
        r.kinds.insert(Kind::Long, Rule::Allow);
        r.write(&dir).unwrap();
        let back = Rules::read(&dir).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.read.iter().filter(|x| x.file).count(), 1);

        let roots = Roots {
            home: Some(dir.clone()),
            extra: back.read_paths(),
        };
        let lib = lib.canonicalize().unwrap();
        let one = one.canonicalize().unwrap();
        let s = |p: PathBuf| p.display().to_string();
        assert!(matches!(
            roots.read(&s(lib.join("parts/a.stl"))),
            Place::Inside(_)
        ));
        assert!(matches!(
            roots.read(&s(one.join("wing.stl"))),
            Place::Inside(_)
        ));
        assert!(matches!(
            roots.read(&s(one.join("other.stl"))),
            Place::Elsewhere(..)
        ));
        assert!(matches!(
            roots.read(&s(lib.join("../x.stl"))),
            Place::Elsewhere(..)
        ));
        assert!(matches!(
            roots.write(&s(lib.join("parts/new.stl"))),
            Place::Outside(_)
        ));

        let mut back = back;
        assert!(back.forget_read(&lib));
        assert!(!back.forget_read(&lib));
        back.write(&dir).unwrap();
        assert_eq!(Rules::read(&dir).unwrap().read.len(), 1);
        std::fs::write(dir.join(RULES_FILE), "[read]\nfolders = [\"parts\"]\n").unwrap();
        assert!(Rules::read(&dir).is_err());
    }
}
