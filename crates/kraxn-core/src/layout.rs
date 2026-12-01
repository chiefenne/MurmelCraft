//! Where things go: the install root, the product and version folders and
//! the folder of program links on the PATH, for each system and scope.
//!
//! ```text
//! <root>/<Title>/<version>/bin/    the programs of one version
//! <root>/<Title>/<version>/kraxn.toml   what Kraxn installed there
//! <root>/<Title>/current -> <version>   the default (macOS and Linux)
//! <root>/<Title>/default.txt            the default (Windows)
//! <bin>/<program>                       links to the default's programs
//! ```
//!
//! On Linux with the system scope the root is `/opt/foehncraft`, which is
//! also the layout of `tools/install-shared.sh` (`<root>/<Title>/<version>`,
//! env.sh, env.csh, module files, use.sh), so either one sees the other's
//! versions; installs below `/opt/<Title>` (earlier versions of both) are
//! still found.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalogue::Product;
use crate::diag::{Res, diag};
use crate::platform::{Os, Platform};

/// The folder that holds the three products of a system install on Linux.
pub const SUITE_ROOT: &str = "/opt/foehncraft";

/// For you alone, or for every user of the computer (needs administrator
/// rights for the copy into the system folders).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    User,
    System,
}

/// The parts of the environment that decide the default folders, taken
/// from the process or set by tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%` on Windows.
    pub local_app_data: Option<PathBuf>,
    /// `%ProgramFiles%` on Windows.
    pub program_files: Option<PathBuf>,
    /// `%APPDATA%` on Windows (the user's Start menu is below it).
    pub app_data: Option<PathBuf>,
    /// `%ProgramData%` on Windows (everybody's Start menu).
    pub program_data: Option<PathBuf>,
    /// `PATH`, split.
    pub path: Vec<PathBuf>,
    /// Where tools often are besides the PATH (Homebrew, CMake on
    /// Windows): a program started from the Dock gets a short PATH.
    pub tool_dirs: Vec<PathBuf>,
}

impl Env {
    pub fn from_process() -> Self {
        let var = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            home: var("HOME").or_else(|| var("USERPROFILE")),
            local_app_data: var("LOCALAPPDATA"),
            program_files: var("ProgramFiles"),
            app_data: var("APPDATA"),
            program_data: var("ProgramData"),
            path: std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
            tool_dirs: default_tool_dirs(),
        }
    }

    pub fn on_path(&self, dir: &Path) -> bool {
        self.path.iter().any(|p| p == dir)
    }
}

fn default_tool_dirs() -> Vec<PathBuf> {
    let fixed: &[&str] = if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
    } else if cfg!(windows) {
        &[]
    } else {
        &[
            "/usr/local/bin",
            "/usr/bin",
            "/usr/lib64/openmpi/bin",
            "/usr/lib/x86_64-linux-gnu/openmpi/bin",
            "/usr/lib/aarch64-linux-gnu/openmpi/bin",
        ]
    };
    let mut v: Vec<PathBuf> = fixed.iter().map(PathBuf::from).collect();
    if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
        v.push(pf.join("CMake").join("bin"));
        v.push(pf.join("Git").join("cmd"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        v.push(l.join("Microsoft").join("WindowsApps"));
    }
    v
}

/// Who may read what Kraxn installs (macOS and Linux; Windows keeps the
/// access rules of its folders): the mode of folders and of files, and
/// optionally the group they belong to. Programs get the execute bits
/// that match the read bits of `file`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perms {
    pub dir: u32,
    pub file: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

impl Default for Perms {
    /// Everybody may read and run: folders 755, files 644.
    fn default() -> Self {
        Self {
            dir: 0o755,
            file: 0o644,
            group: None,
        }
    }
}

impl Perms {
    /// The permissions a plan asks for: `kind` is `everyone` (default),
    /// `group` (750/640, needs `group`) or `custom` (needs both modes);
    /// `dir_mode` and `file_mode` (octal text such as `0750`) override
    /// the preset.
    pub fn resolve(
        kind: Option<&str>,
        group: Option<&str>,
        dir_mode: Option<&str>,
        file_mode: Option<&str>,
    ) -> Res<Self> {
        let bad = |m: String| diag("KRX010", m);
        let mode = |name: &str, t: &str| -> Res<u32> {
            let d = t.trim().trim_start_matches("0o");
            u32::from_str_radix(d, 8)
                .ok()
                .filter(|m| *m <= 0o777)
                .ok_or_else(|| bad(format!("{name} {t:?} is not an octal mode such as 0755")))
        };
        let group = group.map(str::trim).filter(|g| !g.is_empty());
        let mut p = match kind.unwrap_or("everyone") {
            "everyone" => {
                if group.is_some() {
                    return Err(bad(
                        "a group needs permissions = \"group\" (or \"custom\")".into()
                    ));
                }
                Self::default()
            }
            "group" => {
                if group.is_none() {
                    return Err(bad("permissions = \"group\" needs a group name".into()));
                }
                Self {
                    dir: 0o750,
                    file: 0o640,
                    group: None,
                }
            }
            "custom" => {
                if dir_mode.is_none() || file_mode.is_none() {
                    return Err(bad(
                        "permissions = \"custom\" needs dir_mode and file_mode".into()
                    ));
                }
                Self::default()
            }
            other => {
                return Err(bad(format!(
                    "permissions {other:?} is not everyone, group or custom"
                )));
            }
        };
        if let Some(m) = dir_mode {
            p.dir = mode("dir_mode", m)?;
        }
        if let Some(m) = file_mode {
            p.file = mode("file_mode", m)?;
        }
        if let Some(g) = group {
            if !g
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                || g.starts_with('-')
            {
                return Err(bad(format!("{g:?} is not a group name")));
            }
            p.group = Some(g.to_string());
        }
        p.check()?;
        Ok(p)
    }

    /// Refuses modes anybody could write, and modes that lock out the
    /// user who installs.
    pub fn check(&self) -> Res<()> {
        let bad = |m: String| diag("KRX010", m);
        for (what, m) in [("dir_mode", self.dir), ("file_mode", self.file)] {
            if m & 0o002 != 0 {
                return Err(bad(format!(
                    "{what} {m:04o} lets every user write into the install; remove the last write bit"
                )));
            }
        }
        if self.dir & 0o700 != 0o700 {
            return Err(bad(format!(
                "dir_mode {:04o} locks out the owner; folders need at least 0700",
                self.dir
            )));
        }
        if self.file & 0o600 != 0o600 {
            return Err(bad(format!(
                "file_mode {:04o} locks out the owner; files need at least 0600",
                self.file
            )));
        }
        Ok(())
    }

    /// The mode of a file that runs: the read bits copied to execute.
    pub fn exec(&self) -> u32 {
        self.file | ((self.file & 0o444) >> 2)
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub scope: Scope,
    pub platform: Platform,
    /// Who may read the install (default: everybody).
    #[serde(default)]
    pub perms: Perms,
    /// The folder that holds one folder per product.
    pub root: PathBuf,
    /// The folder of program links that goes on the PATH.
    pub bin: PathBuf,
}

impl Layout {
    /// The default folders of `scope`, or below `prefix` if given
    /// (`<prefix>/<Title>/...` and `<prefix>/bin`).
    pub fn new(scope: Scope, platform: Platform, env: &Env, prefix: Option<&Path>) -> Res<Self> {
        if let Some(p) = prefix {
            if !p.is_absolute() {
                return Err(diag(
                    "KRX010",
                    format!("the install folder {} must be a full path", p.display()),
                ));
            }
            return Ok(Self {
                scope,
                platform,
                root: p.to_path_buf(),
                bin: p.join("bin"),
                perms: Perms::default(),
            });
        }
        let need = |v: &Option<PathBuf>, what: &str| {
            v.clone().ok_or_else(|| {
                diag(
                    "KRX010",
                    format!("{what} is not set, so Kraxn cannot find the default install folder; give one"),
                )
            })
        };
        let (root, bin) = match (platform.os, scope) {
            (Os::Windows, Scope::User) => {
                let r = need(&env.local_app_data, "LOCALAPPDATA")?
                    .join("Programs")
                    .join("Kraxn");
                (r.clone(), r.join("bin"))
            }
            (Os::Windows, Scope::System) => {
                let r = need(&env.program_files, "ProgramFiles")?.join("Kraxn");
                (r.clone(), r.join("bin"))
            }
            (_, Scope::User) => {
                let h = need(&env.home, "HOME")?;
                (h.join(".local").join("opt"), h.join(".local").join("bin"))
            }
            // the programs are a suite: /opt/foehncraft/<Title>/<version>
            (Os::Linux, Scope::System) => {
                (PathBuf::from(SUITE_ROOT), PathBuf::from("/usr/local/bin"))
            }
            (_, Scope::System) => (PathBuf::from("/opt"), PathBuf::from("/usr/local/bin")),
        };
        Ok(Self {
            scope,
            platform,
            perms: Perms::default(),
            root,
            bin,
        })
    }

    /// Whether the install needs its modes set: a system install (what
    /// the copy made under root's umask) or modes of your own.
    pub fn sets_perms(&self) -> bool {
        self.platform.unix() && (self.scope == Scope::System || !self.perms.is_default())
    }

    /// The action that sets the modes (and group) of `path` and below.
    pub fn readable(&self, path: &Path) -> crate::actions::Action {
        crate::actions::Action::Readable {
            path: path.to_path_buf(),
            perms: self.perms.clone(),
            recursive: true,
        }
    }

    /// The same for `path` alone, without what is in it.
    pub fn readable_dir(&self, path: &Path) -> crate::actions::Action {
        crate::actions::Action::Readable {
            path: path.to_path_buf(),
            perms: self.perms.clone(),
            recursive: false,
        }
    }

    pub fn with_perms(mut self, perms: Perms) -> Self {
        self.perms = perms;
        self
    }

    /// The folders of Kraxn before the suite root (`/opt/<Title>`), to
    /// find installs of an earlier Kraxn or of `install-shared.sh`.
    pub fn legacy(&self) -> Option<Self> {
        (self.scope == Scope::System
            && self.platform.os == Os::Linux
            && self.root == Path::new(SUITE_ROOT))
        .then(|| Self {
            root: PathBuf::from("/opt"),
            ..self.clone()
        })
    }

    pub fn product_dir(&self, p: &Product) -> PathBuf {
        self.root.join(&p.title)
    }

    pub fn version_dir(&self, p: &Product, version: &str) -> PathBuf {
        self.product_dir(p).join(version)
    }

    /// `current`, the link to the default version (macOS and Linux).
    pub fn current_link(&self, p: &Product) -> PathBuf {
        self.product_dir(p).join("current")
    }

    /// `default.txt`, the default version on Windows (no links there
    /// without administrator rights or developer mode).
    pub fn default_file(&self, p: &Product) -> PathBuf {
        self.product_dir(p).join("default.txt")
    }

    /// The module files (Environment Modules, Lmod) of the product.
    pub fn modulefiles(&self, p: &Product) -> PathBuf {
        self.product_dir(p).join("modulefiles").join(&p.archive)
    }

    /// The program link on the PATH.
    pub fn bin_link(&self, program: &str) -> PathBuf {
        self.bin.join(self.platform.exe(program))
    }

    /// Where a link in `bin` points: through `current` on macOS and Linux
    /// (a new default needs no new links), straight to the version's file
    /// on Windows (hard links).
    pub fn bin_target(&self, p: &Product, version: &str, program: &str) -> PathBuf {
        let exe = self.platform.exe(program);
        if self.platform.unix() {
            self.current_link(p).join("bin").join(exe)
        } else {
            self.version_dir(p, version).join("bin").join(exe)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::Catalogue;

    fn env() -> Env {
        Env {
            home: Some("/home/ann".into()),
            local_app_data: Some(r"C:\Users\ann\AppData\Local".into()),
            program_files: Some(r"C:\Program Files".into()),
            app_data: None,
            program_data: None,
            path: vec![],
            tool_dirs: vec![],
        }
    }

    /// Invariant: the system scope on Linux puts a version where
    /// install-shared.sh puts it (/opt/foehncraft/<Title>/<version>), and the user
    /// scope under ~/.local/opt with links in ~/.local/bin. Breaks if the
    /// folders move, which would hide installs of the script from Kraxn
    /// and the other way round; no other test pins the folders.
    #[test]
    fn folders_match_install_shared() {
        let c = Catalogue::builtin().unwrap();
        let foehn = c.get("foehncraft").unwrap();
        let linux = Platform::parse("linux", "x86_64").unwrap();
        let sys = Layout::new(Scope::System, linux, &env(), None).unwrap();
        assert_eq!(
            sys.version_dir(foehn, "1.3.0"),
            Path::new("/opt/foehncraft/Foehncraft/1.3.0")
        );
        assert_eq!(
            sys.current_link(foehn),
            Path::new("/opt/foehncraft/Foehncraft/current")
        );
        assert_eq!(
            sys.modulefiles(foehn),
            Path::new("/opt/foehncraft/Foehncraft/modulefiles/foehncraft")
        );
        let user = Layout::new(Scope::User, linux, &env(), None).unwrap();
        assert_eq!(user.root, Path::new("/home/ann/.local/opt"));
        assert_eq!(
            user.bin_link("foehn"),
            Path::new("/home/ann/.local/bin/foehn")
        );
        assert_eq!(
            user.bin_target(foehn, "1.3.0", "foehn"),
            Path::new("/home/ann/.local/opt/Foehncraft/current/bin/foehn")
        );
        let win = Platform::parse("windows", "x86_64").unwrap();
        let w = Layout::new(Scope::User, win, &env(), None).unwrap();
        assert_eq!(
            w.bin_target(foehn, "1.3.0", "foehn"),
            Path::new(r"C:\Users\ann\AppData\Local")
                .join("Programs/Kraxn/Foehncraft/1.3.0/bin/foehn.exe")
        );
        let rel = Layout::new(Scope::User, linux, &env(), Some(Path::new("opt")));
        assert_eq!(rel.map_err(|d| d.code), Err("KRX010".into()));
    }

    /// Invariant: permissions are resolved from the plan's words, and
    /// modes anybody could write or that lock out the owner are refused.
    /// Breaks if a typo could make an install world-writable.
    #[test]
    fn permissions_resolve_and_refuse_bad_modes() {
        assert_eq!(
            Perms::resolve(None, None, None, None).unwrap(),
            Perms::default()
        );
        let g = Perms::resolve(Some("group"), Some("cfd"), None, None).unwrap();
        assert_eq!(
            (g.dir, g.file, g.group.as_deref()),
            (0o750, 0o640, Some("cfd"))
        );
        assert_eq!(g.exec(), 0o750);
        let c = Perms::resolve(Some("custom"), None, Some("0775"), Some("0664")).unwrap();
        assert_eq!((c.dir, c.file), (0o775, 0o664));
        assert!(Perms::resolve(Some("custom"), None, Some("0777"), Some("0644")).is_err());
        assert!(Perms::resolve(Some("custom"), None, Some("0055"), Some("0644")).is_err());
        assert!(Perms::resolve(Some("group"), None, None, None).is_err());
        assert!(Perms::resolve(None, Some("cfd"), None, None).is_err());
        assert!(Perms::resolve(Some("group"), Some("-x; rm"), None, None).is_err());
    }
}
