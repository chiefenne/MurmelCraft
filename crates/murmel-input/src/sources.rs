//! Starting the sources: the driver, the direct HID read, or both.

use std::sync::mpsc::{Receiver, channel};

use crate::{Event, Sink, Source, Wake, hid, mac_driver};

/// Which sources to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The driver where it is installed, else the direct read (the
    /// window's choice: the driver holds the device when installed).
    Auto,
    Driver,
    Hid,
    /// Both at once (the probe, to see which one delivers).
    Both,
}

impl Which {
    pub fn parse(s: &str) -> Option<Which> {
        Some(match s {
            "auto" => Which::Auto,
            "driver" => Which::Driver,
            "hid" => Which::Hid,
            "both" => Which::Both,
            _ => return None,
        })
    }
}

/// The running sources and their events; dropping it stops them.
pub struct Sources {
    pub rx: Receiver<Event>,
    /// What started and what did not, for the status and the probe.
    pub started: Vec<(Source, Result<(), String>)>,
    _hid: Option<hid::Reader>,
    driver: Option<mac_driver::Client>,
}

impl Sources {
    /// The driver's client, while one is registered.
    pub fn driver(&self) -> Option<&mac_driver::Client> {
        self.driver.as_ref()
    }
}

/// `wake` builds a fresh wake-up call for each source (or none).
pub fn start(which: Which, app_name: &str, wake: &dyn Fn() -> Option<Wake>) -> Sources {
    let (tx, rx) = channel();
    let driver_wanted = match which {
        Which::Auto => mac_driver::available(),
        Which::Driver | Which::Both => true,
        Which::Hid => false,
    };
    let hid_wanted = match which {
        Which::Auto => !mac_driver::available(),
        Which::Hid | Which::Both => true,
        Which::Driver => false,
    };
    let mut started = Vec::new();
    let mut driver = None;
    if driver_wanted {
        let sink = Sink {
            tx: tx.clone(),
            wake: wake(),
        };
        match mac_driver::start(sink, app_name) {
            Ok(c) => {
                driver = Some(c);
                started.push((Source::Driver, Ok(())));
            }
            Err(e) => started.push((Source::Driver, Err(e))),
        }
    }
    let mut hid_reader = None;
    if hid_wanted {
        hid_reader = Some(hid::start(Sink { tx, wake: wake() }));
        started.push((Source::Hid, Ok(())));
    }
    Sources {
        rx,
        started,
        _hid: hid_reader,
        driver,
    }
}
