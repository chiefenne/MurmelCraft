//! The device read directly as a HID device, on a thread of its own.
//!
//! Works where no driver holds the device: macOS without the 3Dconnexion
//! driver, Linux without spacenavd (with a udev rule giving the user the
//! hidraw node), Windows. On macOS the device is opened shared, so other
//! programs keep it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use hidapi::{DeviceInfo, HidApi};

use crate::decode::{State, decode, is_six_axis};
use crate::{Event, Sink, Source};

/// A running reader; dropping it stops the thread.
pub struct Reader {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// One six-axis device the system lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
}

fn found(d: &DeviceInfo) -> Found {
    Found {
        name: d.product_string().unwrap_or("").trim().to_owned(),
        vendor: d.vendor_id(),
        product: d.product_id(),
    }
}

fn six_axis(api: &HidApi) -> Vec<&DeviceInfo> {
    api.device_list()
        .filter(|d| is_six_axis(d.vendor_id(), d.usage_page(), d.usage()))
        .collect()
}

/// The six-axis devices the system lists now (the probe's first line).
pub fn list() -> Result<Vec<Found>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    Ok(six_axis(&api).into_iter().map(found).collect())
}

/// Start reading: the thread waits for a device, reads it until it goes
/// away, then waits again.
pub fn start(sink: Sink) -> Reader {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = std::thread::Builder::new()
        .name("spacemouse-hid".into())
        .spawn(move || run(&sink, &flag))
        .ok();
    Reader { stop, thread }
}

fn nap(stop: &AtomicBool, ms: u64) {
    for _ in 0..ms / 50 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn run(sink: &Sink, stop: &AtomicBool) {
    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            sink.send(Event::Problem {
                source: Source::Hid,
                text: e.to_string(),
            });
            return;
        }
    };
    // The last problem told, so a device that cannot be opened is not
    // reported every second.
    let mut told = String::new();
    while !stop.load(Ordering::Relaxed) {
        let _ = api.refresh_devices();
        let mut opened = None;
        for d in six_axis(&api) {
            match d.open_device(&api) {
                Ok(dev) => {
                    opened = Some((dev, found(d)));
                    break;
                }
                Err(e) => {
                    let text = format!("{}: {e}", found(d).name);
                    if text != told {
                        sink.send(Event::Problem {
                            source: Source::Hid,
                            text: text.clone(),
                        });
                        told = text;
                    }
                }
            }
        }
        let Some((dev, info)) = opened else {
            nap(stop, 1000);
            continue;
        };
        told.clear();
        if !sink.send(Event::Connected {
            source: Source::Hid,
            name: info.name,
        }) {
            return;
        }
        let mut state = State::default();
        let mut buf = [0u8; 64];
        while !stop.load(Ordering::Relaxed) {
            match dev.read_timeout(&mut buf, 100) {
                Ok(0) => {}
                Ok(n) => {
                    let r = decode(buf.get(..n).unwrap_or(&[]));
                    if state.apply(r)
                        && !sink.send(Event::State {
                            source: Source::Hid,
                            raw: state.raw,
                            buttons: state.buttons,
                        })
                    {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        sink.send(Event::Disconnected {
            source: Source::Hid,
        });
    }
}
