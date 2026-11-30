//! `murmel spacemouse list` and `murmel spacemouse probe`: the six-axis
//! device on the command line, for checking it on real hardware.

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use murmel_engine::i18n::I18n;
use murmel_input::probe::{Phase, Probe};
use murmel_input::sources::{self, Which};
use murmel_input::{Event, Map, Source, hid, mac_driver};

pub const USAGE: &str =
    "  murmel spacemouse list                the six-axis devices the system lists
  murmel spacemouse probe [--source auto|driver|hid|both] [--app NAME] [--raw] [--seconds N]
                                        guided check of a SpaceMouse: asks for six
                                        moves and the side buttons and prints which
                                        raw axis each drives (--raw: live values)";

pub fn run(args: &[&str]) -> Result<ExitCode, String> {
    let flag = |name: &str| args.iter().position(|a| *a == name);
    let value = |name: &str| flag(name).and_then(|i| args.get(i + 1)).copied();
    match args.first() {
        Some(&"list") => {
            println!(
                "3Dconnexion driver: {}",
                if mac_driver::available() {
                    "installed"
                } else {
                    "not installed"
                }
            );
            match hid::list() {
                Ok(l) if l.is_empty() => println!("HID: no six-axis device listed"),
                Ok(l) => {
                    for d in l {
                        println!("HID: {} ({:04x}:{:04x})", d.name, d.vendor, d.product);
                    }
                }
                Err(e) => println!("HID: {e}"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(&"probe") => {
            let which = match value("--source") {
                Some(s) => Which::parse(s).ok_or("--source takes auto, driver, hid or both")?,
                None => Which::Both,
            };
            let seconds: u64 = match value("--seconds") {
                Some(s) => s.parse().map_err(|_| "--seconds takes a whole number")?,
                None => 120,
            };
            let app = value("--app").map_or_else(front_app_name, str::to_owned);
            probe(which, &app, flag("--raw").is_some(), seconds)
        }
        _ => Err(format!("spacemouse takes list or probe\n{USAGE}")),
    }
}

/// The name the driver should know us by. Its events go to the program in
/// front, and in a terminal that is the terminal, not `murmel`.
fn front_app_name() -> String {
    match std::env::var("TERM_PROGRAM").as_deref() {
        Ok("Apple_Terminal") => "Terminal".into(),
        Ok("iTerm.app") => "iTerm2".into(),
        Ok("vscode") => "Code".into(),
        Ok(other) if !other.is_empty() => other.into(),
        _ => "murmel".into(),
    }
}

fn axes_line(source: Source, raw: &[i16; 6], buttons: u32) -> String {
    let a = Map::of(source).apply(raw);
    format!(
        "{:<6} raw {:>5} {:>5} {:>5} {:>5} {:>5} {:>5}   puck tx {:+.2} ty {:+.2} tz {:+.2} rx {:+.2} ry {:+.2} rz {:+.2}   buttons {buttons:#x}",
        source.key(),
        raw[0],
        raw[1],
        raw[2],
        raw[3],
        raw[4],
        raw[5],
        a[0],
        a[1],
        a[2],
        a[3],
        a[4],
        a[5]
    )
}

fn probe(which: Which, app: &str, raw_mode: bool, seconds: u64) -> Result<ExitCode, String> {
    let i18n = I18n::english()?;
    let s = sources::start(which, app, &|| None);
    for (src, r) in &s.started {
        match r {
            Ok(()) if *src == Source::Driver => {
                println!(
                    "driver: registered as \"{app}\" (it sends motion to the program in front)"
                )
            }
            Ok(()) => println!("{}: started", src.key()),
            Err(e) => println!("{}: {e}", src.key()),
        }
    }
    // Enter skips a button (a device with fewer buttons).
    let (skip_tx, skip_rx) = channel();
    if !raw_mode {
        std::thread::spawn(move || {
            for _ in std::io::stdin().lock().lines() {
                if skip_tx.send(()).is_err() {
                    break;
                }
            }
        });
        println!("\n{}\n", i18n.tr("spacemouse-probe-intro"));
        println!("{}", i18n.tr("spacemouse-probe-waiting"));
    }
    let t0 = Instant::now();
    let end = t0 + Duration::from_secs(seconds);
    let mut active: Option<Probe> = None;
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut last_print = Instant::now() - Duration::from_secs(1);
    let mut held: Option<([i16; 6], u32)> = None;
    while Instant::now() < end {
        if skip_rx.try_recv().is_ok()
            && let Some(p) = active.as_mut()
            && matches!(p.phase, Phase::Button(_) | Phase::ButtonUp(_))
        {
            p.skip();
            println!(
                "{}",
                i18n.tr(&format!("spacemouse-probe-{}", p.phase.key()))
            );
        }
        let e = match s.rx.recv_timeout(Duration::from_millis(100)) {
            Ok(e) => e,
            // A cap held still sends no new state; the hold still counts.
            Err(RecvTimeoutError::Timeout) => {
                if let (Some(p), Some((raw, b))) = (active.as_mut(), held)
                    && p.feed(&raw, b, t0.elapsed().as_secs_f64())
                {
                    println!(
                        "{}",
                        i18n.tr(&format!("spacemouse-probe-{}", p.phase.key()))
                    );
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match e {
            Event::Connected { source, name } => {
                println!("{}: device connected {name}", source.key())
            }
            Event::Disconnected { source } => println!("{}: device gone", source.key()),
            Event::Problem { source, text } => println!("{}: {text}", source.key()),
            Event::State {
                source,
                raw,
                buttons,
            } => {
                *counts.entry(source.key()).or_default() += 1;
                if raw_mode {
                    if last_print.elapsed() >= Duration::from_millis(100) {
                        println!("{}", axes_line(source, &raw, buttons));
                        last_print = Instant::now();
                    }
                    continue;
                }
                let p = active.get_or_insert_with(|| {
                    let p = Probe::new(source);
                    println!(
                        "{}: {}",
                        source.key(),
                        i18n.tr(&format!("spacemouse-probe-{}", p.phase.key()))
                    );
                    p
                });
                if p.source != source {
                    continue;
                }
                held = Some((raw, buttons));
                if p.feed(&raw, buttons, t0.elapsed().as_secs_f64()) {
                    let mut line = i18n.tr(&format!("spacemouse-probe-{}", p.phase.key()));
                    if matches!(p.phase, Phase::Button(_)) {
                        line += "  (Enter skips)";
                    }
                    println!("{line}");
                    let _ = std::io::stdout().flush();
                }
                if p.phase == Phase::Done {
                    break;
                }
            }
        }
    }
    println!("\n--- report ---");
    println!(
        "murmel {}  {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    for (k, n) in &counts {
        println!("{k}: {n} states");
    }
    if counts.is_empty() {
        println!("no motion from any source");
        if mac_driver::available() {
            println!(
                "The 3Dconnexion driver is installed: it holds the device and sends motion only to the program in front. Run `murmelcraft --spacemouse-probe` instead."
            );
        }
        return Ok(ExitCode::from(1));
    }
    match &active {
        Some(p) => print!("{}", p.report()),
        None => println!("raw values only"),
    }
    Ok(ExitCode::SUCCESS)
}
