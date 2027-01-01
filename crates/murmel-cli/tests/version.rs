//! `murmel --version`, as scripts and bug reports call it.

use std::process::Command;

/// Invariant: `--version` and `-V` print one line, `murmel <version>`, and
/// succeed. Breaks when the flag falls through to "unknown command" (exit
/// code 2). No other test starts the `murmel` program itself.
#[test]
fn version_flag_prints_one_line() {
    for flag in ["--version", "-V"] {
        let out = Command::new(env!("CARGO_BIN_EXE_murmel"))
            .arg(flag)
            .output()
            .expect("murmel starts");
        assert!(out.status.success(), "{flag}: {:?}", out.status);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("murmel {}\n", env!("CARGO_PKG_VERSION")),
            "{flag}"
        );
        assert!(out.stderr.is_empty(), "{flag} writes to stderr");
    }
}
