//! Starting other programs. On Windows no console window opens for them:
//! Kraxn's window runs without one, and a package manager, PowerShell or
//! cargo would otherwise each flash a black window up.

use std::ffi::OsStr;
use std::process::Command;

/// `Command::new(program)`, without a console window on Windows.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        c.creation_flags(0x0800_0000);
    }
    c
}
