//! The fence around a Python script of the chat (the maintainer's card of
//! 2026-12-23, "the project only"): it reads the project, the folders you
//! added, Python and the system's own files; it writes only in the
//! project's write folders and a scratch folder; it has no network. The
//! operating system holds the fence, not a look at the script: Seatbelt
//! on macOS, Bubblewrap on Linux. Windows has no such program, so there a
//! script runs unfenced and each one asks ([`fence`] is `None`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// What a fenced program reaches. All paths are real ones (links
/// followed): the system compares those.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// Where it starts.
    pub cwd: PathBuf,
    /// Folders and files it reads.
    pub read: Vec<PathBuf>,
    /// Folders it reads and writes.
    pub write: Vec<PathBuf>,
    /// Folders and files inside those that stay hidden.
    pub hide: Vec<PathBuf>,
    /// Read everything (only for our own question to a Python, before its
    /// folders are known).
    pub read_all: bool,
}

/// A way of this system to fence a program in.
#[derive(Clone, Debug, PartialEq)]
pub enum Fence {
    Seatbelt,
    Bubblewrap(PathBuf),
}

/// The system's own folders, needed to run any program.
const SYSTEM_LINUX: &[&str] = &[
    "/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/etc", "/opt", "/nix", "/sys",
];
const SYSTEM_MAC: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/System",
    "/Library",
    "/Applications",
    "/opt",
    "/dev",
    "/private/etc",
    "/private/var/db",
    "/private/var/select",
];

const SEATBELT: &str = "/usr/bin/sandbox-exec";

/// The fence of this computer, tried out once; none where there is none
/// or it does not work (a container or a system that forbids it).
pub fn fence() -> Option<&'static Fence> {
    static FENCE: OnceLock<Option<Fence>> = OnceLock::new();
    FENCE
        .get_or_init(|| {
            let f = if cfg!(target_os = "macos") {
                Path::new(SEATBELT).exists().then_some(Fence::Seatbelt)
            } else if cfg!(target_os = "linux") {
                ["/usr/bin/bwrap", "/usr/local/bin/bwrap", "/bin/bwrap"]
                    .iter()
                    .map(PathBuf::from)
                    .find(|p| p.exists())
                    .map(Fence::Bubblewrap)
            } else {
                None
            }?;
            let reach = Reach {
                cwd: "/".into(),
                ..Default::default()
            };
            f.command(Path::new("/bin/sh"), &reach)
                .args(["-c", "exit 0"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
                .then_some(f)
        })
        .as_ref()
}

impl Fence {
    /// The command that runs `program` inside the fence; add the
    /// program's arguments to it.
    pub fn command(&self, program: &Path, reach: &Reach) -> Command {
        match self {
            Fence::Seatbelt => {
                let mut c = Command::new(SEATBELT);
                c.arg("-p").arg(profile(reach)).arg(program);
                c.current_dir(&reach.cwd);
                c
            }
            Fence::Bubblewrap(exe) => {
                let mut c = Command::new(exe);
                c.args(bwrap_args(reach)).arg("--").arg(program);
                c
            }
        }
    }
}

fn bwrap_args(r: &Reach) -> Vec<std::ffi::OsString> {
    let mut a: Vec<std::ffi::OsString> = Vec::new();
    let mut add = |parts: &[&OsStr]| a.extend(parts.iter().map(|s| s.to_os_string()));
    let o = OsStr::new;
    // no network, no other processes in sight, no capabilities, gone
    // when the chat goes
    for f in ["--unshare-all", "--die-with-parent", "--new-session"] {
        add(&[o(f)]);
    }
    add(&[o("--cap-drop"), o("ALL")]);
    if r.read_all {
        add(&[o("--ro-bind"), o("/"), o("/")]);
    } else {
        for d in SYSTEM_LINUX {
            add(&[o("--ro-bind-try"), o(d), o(d)]);
        }
    }
    add(&[o("--dev"), o("/dev"), o("--proc"), o("/proc")]);
    // sockets of the desktop and of services live in /run
    for d in ["/tmp", "/var/tmp", "/run"] {
        add(&[o("--tmpfs"), o(d)]);
    }
    for p in &r.read {
        add(&[o("--ro-bind-try"), p.as_os_str(), p.as_os_str()]);
    }
    for p in &r.write {
        add(&[o("--bind"), p.as_os_str(), p.as_os_str()]);
    }
    for p in &r.hide {
        if p.is_dir() {
            add(&[o("--tmpfs"), p.as_os_str()]);
        } else {
            add(&[o("--ro-bind"), o("/dev/null"), p.as_os_str()]);
        }
    }
    // the folders above those are the fence's own: a file written there
    // would vanish in silence
    if !r.read_all {
        add(&[o("--remount-ro"), o("/")]);
    }
    add(&[o("--chdir"), r.cwd.as_os_str()]);
    a
}

/// `p` as a string of the profile language.
fn quoted(p: &Path) -> String {
    let s = p.to_string_lossy();
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The Seatbelt profile: everything is denied but what is named.
fn profile(r: &Reach) -> String {
    let list = |ps: &[PathBuf]| {
        ps.iter()
            .map(|p| {
                let kind = if p.is_dir() { "subpath" } else { "literal" };
                format!(" ({kind} {})", quoted(p))
            })
            .collect::<String>()
    };
    let system: Vec<PathBuf> = SYSTEM_MAC.iter().map(PathBuf::from).collect();
    let mut s = String::from(
        "(version 1)\n(deny default)\n\
         (allow process-exec*)\n(allow process-fork)\n\
         (allow signal (target same-sandbox))\n\
         (allow process-info* (target same-sandbox))\n\
         (allow sysctl-read)\n(allow user-preference-read)\n\
         (allow ipc-posix-sem)\n(allow ipc-posix-shm*)\n\
         (allow file-map-executable)\n(allow file-read-metadata)\n\
         (allow mach-lookup\
         \n  (global-name \"com.apple.system.opendirectoryd.libinfo\")\
         \n  (global-name \"com.apple.system.logger\")\
         \n  (global-name \"com.apple.system.notification_center\")\
         \n  (global-name \"com.apple.FontObjectsServer\"))\n\
         (allow file-read* (literal \"/\"))\n",
    );
    if r.read_all {
        s.push_str("(allow file-read*)\n");
    } else {
        s.push_str(&format!("(allow file-read*{})\n", list(&system)));
    }
    for (what, ps) in [
        ("allow file-read*", &r.read),
        ("allow file-read* file-write*", &r.write),
        ("deny file-read* file-write*", &r.hide),
    ] {
        if !ps.is_empty() {
            s.push_str(&format!("({what}{})\n", list(ps)));
        }
    }
    s.push_str(
        "(allow file-write* (literal \"/dev/null\") (literal \"/dev/zero\") (subpath \"/dev/fd\"))\n",
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a path with a quote or a backslash cannot end its
    /// string in the profile and add a rule of its own; what is hidden
    /// comes after what is allowed (the last rule wins), and the network
    /// is not named, so it stays denied. Breaks when a project folder's
    /// name can open the fence.
    #[test]
    fn a_folder_name_cannot_open_the_fence() {
        let r = Reach {
            cwd: "/p".into(),
            read: vec!["/p/a\") (allow network*) (\"\\".into()],
            write: vec!["/p/exports".into()],
            hide: vec!["/p/.env".into()],
            read_all: false,
        };
        let s = profile(&r);
        assert!(
            s.contains(r#"(literal "/p/a\") (allow network*) (\"\\")"#),
            "{s}"
        );
        assert!(s.find("deny file-read*").unwrap() > s.find("/p/exports").unwrap());
        assert_eq!(s.matches("network").count(), 1);
        let a = bwrap_args(&r);
        let at = |x: &str| a.iter().position(|s| s == x).unwrap();
        assert!(at("--unshare-all") < at("--ro-bind-try"));
        assert!(at("/p/.env") > at("/p/exports"));
    }
}
