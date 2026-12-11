//! Administrator rights for the steps that need them, and only for those:
//! the steps go as a file to `kraxn admin-run`, started with the system's
//! own prompt (sudo in a terminal, pkexec on a Linux desktop, the macOS
//! password dialog, Windows UAC through ShellExecuteEx in winadmin.rs).
//! The rest of Kraxn runs as you.

use std::path::{Path, PathBuf};
use std::process::Command;

use kraxn_core::actions::{Elevator, Outcome, Step, run_steps};
use kraxn_core::diag::{Res, diag};
use kraxn_core::platform::Os;
use kraxn_core::tools::is_admin;

pub struct SystemElevator {
    pub os: Os,
    /// A window is asking (pkexec / dialog), not a terminal (sudo).
    pub gui: bool,
}

/// A folder only this user can read (the steps file names what root will
/// copy, so nobody else may change it).
fn private_dir() -> Res<PathBuf> {
    let d = std::env::temp_dir().join(format!(
        "kraxn-admin-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    #[allow(unused_mut)]
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(&d)
        .map_err(|e| diag("KRX007", format!("{}: {e}", d.display())))?;
    Ok(d)
}

fn which(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
        .unwrap_or(false)
}

/// An AppleScript string literal.
fn applescript(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn command(os: Os, gui: bool, exe: &Path, input: &Path, output: &Path) -> Command {
    let (e, i, o) = (
        exe.display().to_string(),
        input.display().to_string(),
        output.display().to_string(),
    );
    match os {
        Os::Macos if gui => {
            let script = format!(
                "do shell script quoted form of {} & \" admin-run \" & quoted form of {} & \" \" & quoted form of {} with administrator privileges",
                applescript(&e),
                applescript(&i),
                applescript(&o)
            );
            let mut c = kraxn_core::proc::command("osascript");
            c.args(["-e", &script]);
            c
        }
        Os::Linux if gui && which("pkexec") => {
            let mut c = kraxn_core::proc::command("pkexec");
            c.args(UMASK_SH).args([&e, "admin-run", &i, &o]);
            c
        }
        _ => {
            let mut c = kraxn_core::proc::command("sudo");
            c.args(UMASK_SH).args([&e, "admin-run", &i, &o]);
            c
        }
    }
}

/// Starts Kraxn with umask 022 (`$0` is Kraxn, the rest its arguments):
/// pkexec and sudo pass on the umask of the user, and with 0007 root would
/// make folders nobody else can enter and a result file the user's Kraxn
/// cannot read.
const UMASK_SH: [&str; 3] = ["/bin/sh", "-c", "umask 022 && exec \"$0\" \"$@\""];

/// The arguments of `kraxn admin-run` for the Windows prompt (a Windows
/// path cannot hold a double quote, so quoting each is enough).
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_params(input: &Path, output: &Path) -> String {
    format!("admin-run \"{}\" \"{}\"", input.display(), output.display())
}

/// What to do when the Windows prompt did not give the rights.
#[cfg_attr(not(windows), allow(dead_code))]
const WINDOWS_WAY_OUT: &str = "Choose \"Only for you\" on the page For whom: Kraxn then \
     installs into your own folder and needs no administrator rights. Or start Kraxn \
     with right click > Run as administrator";

/// Why the Windows prompt for administrator rights did not run the steps,
/// in words, with the way out.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_failure(code: Option<i32>, err: &str) -> String {
    match code {
        // ERROR_CANCELLED
        Some(1223) => format!(
            "you answered No to the Windows prompt for administrator rights. {WINDOWS_WAY_OUT}."
        ),
        _ => format!(
            "Windows could not show its prompt for administrator rights ({err}). {WINDOWS_WAY_OUT}."
        ),
    }
}

/// What pkexec's exit status means, in words.
fn pkexec_failure(code: Option<i32>, stderr: &str, exe: &Path) -> String {
    let why = match code {
        Some(126) => "the request was not authorized or the password window was closed",
        Some(127) => "no password window could open (no polkit agent runs in this desktop session)",
        _ => "pkexec could not start the step",
    };
    let err = stderr.trim();
    format!(
        "the steps that need administrator rights did not run: {why}{}. \
         Run them in a terminal instead: sudo {} text",
        if err.is_empty() {
            String::new()
        } else {
            format!(" ({err})")
        },
        exe.display()
    )
}

impl Elevator for SystemElevator {
    fn run_admin(&mut self, steps: &[Step]) -> Res<Vec<Outcome>> {
        if is_admin() {
            return Ok(run_steps(steps));
        }
        let exe = std::env::current_exe()
            .map_err(|e| diag("KRX008", format!("cannot find Kraxn itself: {e}")))?;
        let dir = private_dir()?;
        let input = dir.join("steps.json");
        let output = dir.join("outcomes.json");
        let text =
            serde_json::to_string(steps).map_err(|e| diag("KRX007", format!("steps: {e}")))?;
        std::fs::write(&input, text)
            .map_err(|e| diag("KRX007", format!("{}: {e}", input.display())))?;
        #[cfg(windows)]
        if self.os == Os::Windows {
            let ran = crate::winadmin::run_as(&exe, &windows_params(&input, &output));
            let read = std::fs::read_to_string(&output)
                .ok()
                .and_then(|t| serde_json::from_str::<Vec<Outcome>>(&t).ok());
            let _ = std::fs::remove_dir_all(&dir);
            return match (read, ran) {
                (Some(o), _) => Ok(o),
                (None, Ok(code)) => Err(diag(
                    "KRX008",
                    format!(
                        "the steps that need administrator rights did not run (Kraxn as \
                         administrator ended with exit code {code}). {WINDOWS_WAY_OUT}."
                    ),
                )),
                (None, Err(e)) => Err(diag(
                    "KRX008",
                    windows_failure(e.raw_os_error(), &e.to_string()),
                )),
            };
        }
        let mut cmd = command(self.os, self.gui, &exe, &input, &output);
        let mut asked = None;
        // pkexec has no terminal to explain itself on: keep what it says
        let status = if self.os == Os::Linux && self.gui && cmd.get_program() == "pkexec" {
            cmd.output().map(|o| {
                asked = Some((
                    o.status.code(),
                    String::from_utf8_lossy(&o.stderr).to_string(),
                ));
                o.status
            })
        } else {
            cmd.status()
        };
        let read = std::fs::read_to_string(&output)
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<Outcome>>(&t).ok());
        let _ = std::fs::remove_dir_all(&dir);
        match (read, status) {
            (Some(o), _) => Ok(o),
            (None, Ok(_)) if asked.is_some() => {
                let (code, err) = asked.unwrap_or_default();
                Err(diag("KRX008", pkexec_failure(code, &err, &exe)))
            }
            (None, Ok(s)) => Err(diag(
                "KRX008",
                format!(
                    "the steps that need administrator rights did not run (refused or cancelled, {s})"
                ),
            )),
            (None, Err(e)) => Err(diag(
                "KRX008",
                format!("could not ask for administrator rights: {e}"),
            )),
        }
    }
}

/// `kraxn admin-run STEPS OUTCOMES`: runs the steps (started elevated by
/// [`SystemElevator`]) and writes what they did.
pub fn admin_run(input: &Path, output: &Path) -> Res<()> {
    let text = std::fs::read_to_string(input)
        .map_err(|e| diag("KRX007", format!("{}: {e}", input.display())))?;
    let steps: Vec<Step> = serde_json::from_str(&text)
        .map_err(|e| diag("KRX010", format!("{}: {e}", input.display())))?;
    let out = run_steps(&steps);
    let text = serde_json::to_string(&out).map_err(|e| diag("KRX007", e.to_string()))?;
    std::fs::write(output, text)
        .map_err(|e| diag("KRX007", format!("{}: {e}", output.display())))?;
    // the user's Kraxn reads it, whatever the umask of root is
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(output, std::fs::Permissions::from_mode(0o644));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the elevated command passes the steps file to
    /// `admin-run` through each system's own prompt: sudo in a terminal,
    /// the macOS dialog with every path quoted, the Windows prompt with
    /// each path in double quotes. Breaks
    /// if a path with a quote or a space could change the command run as
    /// administrator.
    #[test]
    fn elevated_commands_quote_paths() {
        let exe = Path::new("/Apps/K \"x\"/kraxn");
        let (i, o) = (Path::new("/t/in.json"), Path::new("/t/out.json"));
        let c = command(Os::Linux, false, exe, i, o);
        assert_eq!(c.get_program(), "sudo");
        let args: Vec<_> = c.get_args().collect();
        // sudo /bin/sh -c 'umask 022 && exec "$0" "$@"' KRAXN admin-run IN OUT
        assert_eq!(args[0], "/bin/sh");
        assert!(args[2].to_string_lossy().starts_with("umask 022"));
        assert_eq!(args[4], "admin-run");
        let c = command(Os::Macos, true, exe, i, o);
        let script = c.get_args().nth(1).unwrap().to_string_lossy().to_string();
        assert!(
            script.contains(r#"quoted form of "/Apps/K \"x\"/kraxn""#),
            "{script}"
        );
        assert!(script.ends_with("with administrator privileges"));
        let p = windows_params(Path::new(r"C:\T m\in.json"), Path::new(r"C:\T m\out.json"));
        assert_eq!(p, r#"admin-run "C:\T m\in.json" "C:\T m\out.json""#);
    }

    /// Invariant: when the Windows prompt does not run the steps (No, or
    /// Windows cannot show it: os error 50 of issue #408), the message
    /// says why and names the install for you alone, which needs no
    /// administrator rights. Breaks if it only says "could not ask".
    #[test]
    fn windows_failures_name_the_way_out() {
        let m = windows_failure(Some(1223), "cancelled");
        assert!(
            m.contains("answered No") && m.contains("Only for you"),
            "{m}"
        );
        let m = windows_failure(Some(50), "The request is not supported. (os error 50)");
        assert!(
            m.contains("os error 50")
                && m.contains("Only for you")
                && m.contains("Run as administrator"),
            "{m}"
        );
    }

    /// Invariant: a refused or missing pkexec is explained in words with
    /// the terminal fallback. Breaks if the window only says "cancelled".
    #[test]
    fn pkexec_failures_are_explained() {
        let m = pkexec_failure(Some(127), "Error getting authority", Path::new("/x/kraxn"));
        assert!(
            m.contains("polkit agent") && m.contains("sudo /x/kraxn text"),
            "{m}"
        );
        let m = pkexec_failure(Some(126), "", Path::new("/x/kraxn"));
        assert!(m.contains("not authorized"), "{m}");
    }

    /// Invariant: `admin-run` runs the steps of its file and writes their
    /// outcomes for the Kraxn that started it. Breaks if the two sides
    /// stop agreeing on the file formats.
    #[test]
    fn admin_run_writes_outcomes() {
        let d = std::env::temp_dir().join(format!("kraxn-adminrun-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let steps = vec![Step {
            title: "t".into(),
            admin: true,
            actions: vec![kraxn_core::actions::Action::MakeDir {
                path: d.join("made"),
            }],
        }];
        std::fs::write(d.join("in.json"), serde_json::to_string(&steps).unwrap()).unwrap();
        admin_run(&d.join("in.json"), &d.join("out.json")).unwrap();
        let out: Vec<Outcome> =
            serde_json::from_str(&std::fs::read_to_string(d.join("out.json")).unwrap()).unwrap();
        assert!(out[0].ok && d.join("made").is_dir());
        let _ = std::fs::remove_dir_all(&d);
    }
}
