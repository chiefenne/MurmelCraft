//! Administrator rights on Windows through the system itself, with no
//! helper program: whether this process is elevated (its token), and the
//! UAC prompt for `kraxn admin-run` (ShellExecuteEx with the verb
//! "runas"). Before, both went through programs Kraxn started (`net
//! session`, PowerShell's `Start-Process -Verb RunAs`); when Windows
//! refused to start them (os error 50, issue #408 of Foehncraft) Kraxn
//! asked for rights it already had, or could not ask at all.
#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Whether this process runs with administrator rights (an elevated
/// token).
pub fn is_elevated() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process; token is written on success
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut len = 0u32;
    // SAFETY: the buffer is a TOKEN_ELEVATION and its size is passed with it
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut e as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
    };
    // SAFETY: the token was opened above and is closed once
    unsafe { CloseHandle(token) };
    ok != 0 && e.TokenIsElevated != 0
}

/// Starts `exe` with `params` through the UAC prompt and waits for it.
/// Returns its exit code; the error of ShellExecuteEx otherwise (1223,
/// ERROR_CANCELLED, when the person said No).
pub fn run_as(exe: &Path, params: &str) -> std::io::Result<u32> {
    let verb = wide(OsStr::new("runas"));
    let file = wide(exe.as_os_str());
    let params = wide(OsStr::new(params));
    // SAFETY: all-zero is a valid SHELLEXECUTEINFOW (null pointers, no flags)
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 0; // SW_HIDE: admin-run has nothing to show
    // SAFETY: the strings live until the call returns; info is filled above
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    if info.hProcess.is_null() {
        return Ok(0);
    }
    let mut code = 0u32;
    // SAFETY: hProcess is the process just started; it is closed once
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    Ok(code)
}
