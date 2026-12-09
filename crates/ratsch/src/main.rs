//! `ratsch`: the small standalone chat window. Type what you want done;
//! an assistant (Claude Code, a local model, the Claude or OpenAI API,
//! OpenAI Codex) does it with the tools of MurmelCraft, KoflCraft and
//! FoehnCraft, each call judged by the same rules as in MurmelCraft's
//! window (docs/chat.md, "The standalone chat window").

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod logos;
mod store;
mod style;
mod window;
mod words;

#[cfg(test)]
mod window_tests;

use std::process::ExitCode;

const USAGE: &str = "\
ratsch: the chat window of MurmelCraft, KoflCraft and FoehnCraft

  ratsch                 the window
  ratsch --project DIR   the window, in the project folder DIR
  ratsch --version       this version

The chat, its assistants and its rules: docs/chat.md";

fn main() -> ExitCode {
    // Claude Code and Codex start this program again as the chat's relay
    if let Some(code) = murmel_chat::relay::run_if_asked() {
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut project = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--version" | "-V" => {
                println!("ratsch {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" | "help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--project" => match it.next() {
                Some(d) => project = Some(std::path::PathBuf::from(d)),
                None => {
                    eprintln!("--project needs a folder\n\n{USAGE}");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument {other}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    match window::run(project) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ratsch: {e}");
            ExitCode::FAILURE
        }
    }
}
