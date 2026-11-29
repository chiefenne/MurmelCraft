//! Six-axis input devices for MurmelCraft: the 3Dconnexion SpaceMouse
//! family (SpaceMouse Wireless, Pro, Compact, Enterprise, SpaceNavigator,
//! the Universal Receiver).
//!
//! Two sources deliver the same thing, six raw axis counts and a button
//! mask:
//!
//! - [`mac_driver`]: on macOS the 3Dconnexion driver, once installed,
//!   takes the device, so we ask the driver's client library (loaded at run
//!   time from the user's installation) for the values.
//! - [`hid`]: the device read directly as a HID device, where no driver
//!   holds it.
//!
//! [`Map`] turns a source's raw axes into the puck frame ([`Axes`]), the
//! guided [`probe`] measures that map on real hardware, and the window
//! and the engine take it from there. No 3Dconnexion SDK code or header
//! is in this crate: the HID reports follow the USB HID usage tables
//! (Generic Desktop page, Multi-axis Controller), and the driver interface
//! is declared from its documented calls.

pub mod decode;
pub mod hid;
pub mod mac_driver;
pub mod probe;
pub mod sources;

use std::sync::mpsc::Sender;

/// Raw counts of one source, in its own order (HID: x, y, z, rx, ry, rz).
pub type Raw = [i16; 6];

/// The six axes in the puck frame, scaled to -1..1 at full deflection:
/// `[tx, ty, tz, rx, ry, rz]`. The frame is the screen's when you face
/// the device: x to the right, y up, z towards you (right-handed);
/// rotations follow the right-hand rule about those axes. So sliding the
/// cap right gives +tx, pulling it up +ty, pulling it towards you +tz,
/// tilting its top towards you +rx, twisting it anticlockwise seen from
/// above +ry, and tilting it to the left +rz.
pub type Axes = [f32; 6];

/// Where the values came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The installed 3Dconnexion driver (macOS).
    Driver,
    /// The device read directly.
    Hid,
}

impl Source {
    pub fn key(self) -> &'static str {
        match self {
            Source::Driver => "driver",
            Source::Hid => "hid",
        }
    }
}

/// What a reader sends.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A device appeared (its product name, if the source tells it).
    Connected { source: Source, name: String },
    /// The device went away.
    Disconnected { source: Source },
    /// The source could not start or open the device (shown by the probe
    /// and the status, never fatal).
    Problem { source: Source, text: String },
    /// The device's state after a report: all six axes and the buttons
    /// held now (bit 0 = the first button).
    State {
        source: Source,
        raw: Raw,
        buttons: u32,
    },
}

/// Called after each event, so a window can wake up.
pub type Wake = Box<dyn Fn() + Send + Sync>;

/// Where a reader sends its events.
pub struct Sink {
    pub tx: Sender<Event>,
    pub wake: Option<Wake>,
}

impl Sink {
    /// Send one event; false once the receiver is gone.
    pub fn send(&self, e: Event) -> bool {
        let ok = self.tx.send(e).is_ok();
        if let Some(w) = &self.wake {
            w();
        }
        ok
    }
}

/// Counts at full deflection. Devices report about ±350 (SpaceNavigator,
/// SpaceMouse Wireless and Pro); a little more is clamped.
pub const FULL_SCALE: f32 = 350.0;

/// For each puck axis: which raw axis feeds it and with which sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map(pub [(u8, i8); 6]);

impl Map {
    /// The HID axes: x right, y towards you, z down, rotations about
    /// those (a right-handed frame), so the puck's up is -z and its
    /// towards-you is +y; rotations map as the translations. To be
    /// confirmed on hardware by [`probe`].
    pub const HID: Map = Map([(0, 1), (2, -1), (1, 1), (3, 1), (5, -1), (4, 1)]);

    /// The Mac driver passes the device's own axes on, as HID; to be
    /// confirmed on hardware by [`probe`].
    pub const DRIVER: Map = Map::HID;

    pub fn of(source: Source) -> Map {
        match source {
            Source::Driver => Map::DRIVER,
            Source::Hid => Map::HID,
        }
    }

    /// Raw counts to the puck frame, scaled and clamped to -1..1.
    pub fn apply(&self, raw: &Raw) -> Axes {
        let mut a = [0.0; 6];
        for (out, &(i, sign)) in a.iter_mut().zip(self.0.iter()) {
            let v = raw.get(usize::from(i)).copied().unwrap_or(0);
            *out = (f32::from(v) * f32::from(sign) / FULL_SCALE).clamp(-1.0, 1.0);
        }
        a
    }

    /// As `[[raw axis, sign], …]`, the form the probe prints.
    pub fn describe(&self) -> String {
        let parts: Vec<String> = self.0.iter().map(|(i, s)| format!("[{i}, {s}]")).collect();
        format!("[{}]", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the HID map takes the device's frame (x right, y
    /// towards you, z down) to the puck frame (x right, y up, z towards
    /// you) and scales full deflection to 1. Breaks if an axis or a sign
    /// of `Map::HID` changes; the probe on hardware is the only other
    /// check, and it does not run in CI.
    #[test]
    fn hid_map_turns_device_axes_into_the_puck_frame() {
        let m = Map::HID;
        // Pressing down is +z on the device: the puck goes down.
        assert_eq!(
            m.apply(&[0, 0, 350, 0, 0, 0]),
            [0.0, -1.0, 0.0, 0.0, 0.0, 0.0]
        );
        // Pulling towards you is +y on the device.
        assert_eq!(
            m.apply(&[0, 175, 0, 0, 0, 0]),
            [0.0, 0.0, 0.5, 0.0, 0.0, 0.0]
        );
        // Twisting about the device's z (down) is the opposite turn about up.
        assert_eq!(
            m.apply(&[0, 0, 0, 0, 0, 350]),
            [0.0, 0.0, 0.0, 0.0, -1.0, 0.0]
        );
        // Beyond full scale clamps.
        assert_eq!(m.apply(&[700, 0, 0, 0, 0, 0])[0], 1.0);
        assert_eq!(
            m.describe(),
            "[[0, 1], [2, -1], [1, 1], [3, 1], [5, -1], [4, 1]]"
        );
    }

    /// Invariant: unsafe code stays in src/mac_driver.rs. The workspace
    /// forbids it, this crate denies it, and only that file may allow it
    /// (the maintainer's card of 2026-11-29). Breaks if another file of
    /// this crate allows unsafe, or another viewer crate stops using the
    /// workspace lints; the compiler alone would accept both.
    #[test]
    fn unsafe_code_stays_in_the_mac_driver_file() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for entry in std::fs::read_dir(here.join("src")).unwrap() {
            let p = entry.unwrap().path();
            let text = std::fs::read_to_string(&p).unwrap();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            // This file names the attribute in its own check.
            let allows = text
                .lines()
                .any(|l| l.trim_start().starts_with("#![allow(unsafe_code)]"));
            assert_eq!(allows, name == "mac_driver.rs", "{name}");
        }
        let crates = here.parent().unwrap();
        for entry in std::fs::read_dir(crates).unwrap() {
            let dir = entry.unwrap().path();
            let Ok(toml) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
                continue;
            };
            // The two crates that deny unsafe instead of forbidding it:
            // this one, and the installer's window (two Windows console
            // calls, crates/kraxn/Cargo.toml).
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let excepted = name == "murmel-input" || name == "kraxn";
            let uses_workspace = toml.contains("[lints]\nworkspace = true");
            assert_eq!(uses_workspace, !excepted, "{}", dir.display());
        }
    }
}
