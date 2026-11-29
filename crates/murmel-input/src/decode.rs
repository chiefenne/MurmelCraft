//! The SpaceMouse's HID input reports.
//!
//! The device is a Multi-axis Controller (USB HID usage tables, Generic
//! Desktop page 0x01, usage 0x08). Its input reports start with a report
//! id: 1 carries the translations x, y, z as signed 16-bit little-endian
//! counts (older devices) or all six axes (newer ones and the wireless
//! models, 12 bytes), 2 the rotations rx, ry, rz (older devices), and 3
//! the buttons as a little-endian bit mask. Other ids (battery level,
//! LEDs) carry nothing we use.

use crate::Raw;

/// Vendor ids: 3Dconnexion, and Logitech for the older devices it made.
pub const VENDOR_3DCONNEXION: u16 = 0x256F;
pub const VENDOR_LOGITECH: u16 = 0x046D;
/// Generic Desktop page, Multi-axis Controller usage.
pub const USAGE_PAGE: u16 = 0x01;
pub const USAGE_MULTI_AXIS: u16 = 0x08;

/// Whether a HID interface is a six-axis device we read: a
/// Multi-axis Controller of 3Dconnexion, or of Logitech (which makes many
/// other HID devices, so the usage must match). An unknown usage (0, a
/// backend that does not tell) is taken for 3Dconnexion only.
pub fn is_six_axis(vendor: u16, usage_page: u16, usage: u16) -> bool {
    let multi_axis = usage_page == USAGE_PAGE && usage == USAGE_MULTI_AXIS;
    match vendor {
        VENDOR_3DCONNEXION => multi_axis || (usage_page == 0 && usage == 0),
        VENDOR_LOGITECH => multi_axis,
        _ => false,
    }
}

/// One input report, decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Translation([i16; 3]),
    Rotation([i16; 3]),
    Axes(Raw),
    Buttons(u32),
    /// A report we do not use, or one too short.
    Other,
}

fn i16_at(b: &[u8], i: usize) -> Option<i16> {
    Some(i16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

/// Decode one report as read from the device: the report id, then its
/// data.
pub fn decode(report: &[u8]) -> Report {
    let Some((&id, data)) = report.split_first() else {
        return Report::Other;
    };
    let three =
        |d: &[u8]| -> Option<[i16; 3]> { Some([i16_at(d, 0)?, i16_at(d, 2)?, i16_at(d, 4)?]) };
    match id {
        1 if data.len() >= 12 => {
            let mut a = [0; 6];
            for (k, v) in a.iter_mut().enumerate() {
                *v = i16_at(data, 2 * k).unwrap_or(0);
            }
            Report::Axes(a)
        }
        1 => three(data).map_or(Report::Other, Report::Translation),
        2 => three(data).map_or(Report::Other, Report::Rotation),
        3 if !data.is_empty() => {
            let mut b = [0u8; 4];
            for (o, i) in b.iter_mut().zip(data.iter()) {
                *o = *i;
            }
            Report::Buttons(u32::from_le_bytes(b))
        }
        _ => Report::Other,
    }
}

/// The device's state, built up from its reports: older devices send
/// translations and rotations in separate reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub raw: Raw,
    pub buttons: u32,
}

impl State {
    /// Take in one report; true if it changed the axes or the buttons.
    pub fn apply(&mut self, r: Report) -> bool {
        let before = *self;
        match r {
            Report::Translation(t) => self.raw[..3].copy_from_slice(&t),
            Report::Rotation(t) => self.raw[3..].copy_from_slice(&t),
            Report::Axes(a) => self.raw = a,
            Report::Buttons(b) => self.buttons = b,
            Report::Other => {}
        }
        *self != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn le(v: &[i16]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Invariant: the three report layouts decode to the same state:
    /// split translation and rotation reports (older devices) and one
    /// 12-byte report (wireless models) give identical axes, and the
    /// button mask is little-endian over however many bytes come. Breaks
    /// if an offset, the byte order or the 12-byte rule changes; nothing
    /// else reads raw reports.
    #[test]
    fn split_and_whole_reports_give_one_state() {
        let axes = [120, -45, 300, -7, 0, -350];
        let mut a = State::default();
        let mut r1 = vec![1];
        r1.extend(le(&axes[..3]));
        let mut r2 = vec![2];
        r2.extend(le(&axes[3..]));
        assert!(a.apply(decode(&r1)));
        assert!(a.apply(decode(&r2)));
        let mut b = State::default();
        let mut whole = vec![1];
        whole.extend(le(&axes));
        assert!(b.apply(decode(&whole)));
        assert_eq!(a, b);
        assert_eq!(a.raw, axes);
        // Buttons: left is bit 0, right bit 1, over two bytes here.
        assert!(a.apply(decode(&[3, 0b10, 0])));
        assert_eq!(a.buttons, 2);
        assert!(!a.apply(decode(&[3, 0b10, 0])), "same state, no change");
        // Short and unknown reports change nothing.
        assert_eq!(decode(&[1, 5]), Report::Other);
        assert_eq!(decode(&[0x17, 80]), Report::Other);
        assert_eq!(decode(&[]), Report::Other);
    }

    /// Invariant: only six-axis interfaces are opened: 3Dconnexion's
    /// Multi-axis Controllers, Logitech's only with that usage (a Logitech
    /// keyboard or receiver must not be read). Breaks if the Logitech
    /// usage check goes; the reader would then open keyboards.
    #[test]
    fn only_multi_axis_interfaces_are_read() {
        assert!(is_six_axis(VENDOR_3DCONNEXION, 1, 8));
        assert!(is_six_axis(VENDOR_3DCONNEXION, 0, 0));
        assert!(!is_six_axis(VENDOR_3DCONNEXION, 1, 6), "its keyboard part");
        assert!(is_six_axis(VENDOR_LOGITECH, 1, 8));
        assert!(!is_six_axis(VENDOR_LOGITECH, 1, 6));
        assert!(!is_six_axis(VENDOR_LOGITECH, 0, 0));
        assert!(!is_six_axis(0x1234, 1, 8));
    }
}
