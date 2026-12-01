//! The 3Dconnexion driver on macOS, through its client library.
//!
//! Once the 3Dconnexion driver is installed it takes the device, so a
//! program can no longer read it as a HID device; it registers with the
//! driver instead and gets the device state from it. The library is the
//! user's installation (`/Library/Frameworks/3DconnexionClient.framework`),
//! loaded at run time; nothing of it ships with MurmelCraft, and a Mac
//! without it simply has no driver source.
//!
//! The calls are declared here from the driver's documented interface:
//! set the handlers (on a thread of the driver's), register as a client
//! that takes the device over (the driver's own button assignments then
//! stay out of the way), ask for every axis and button, and unregister
//! and clean up at the end. Each device state message carries the state
//! record parsed by [`parse_state`].
//!
//! The library is loaded once and stays loaded: a reconnect
//! ([`Client`] dropped, [`start`] again) only unregisters and registers,
//! as switching the SpaceMouse off and on in Settings does. After
//! registering, [`Client::device`] asks the driver for its device, so the
//! window can tell a registration that took from one that did not.
//!
//! This is the only file of the workspace that allows `unsafe` (the
//! maintainer's card of 2026-11-29): loading the library, calling it, and
//! copying the record the driver points at. Every block says why it holds.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use libloading::Library;

use crate::{Event, Raw, Sink, Source};

/// Where the driver installs its client library.
pub const FRAMEWORK: &str = "/Library/Frameworks/3DconnexionClient.framework/3DconnexionClient";

/// Any application signature: the driver then matches the client by its
/// name against the application in front.
const SIGNATURE_WILDCARD: u32 = u32::from_be_bytes(*b"****");
/// Take the device over: the driver sends us the state and runs none of
/// its own assignments.
const MODE_TAKE_OVER: u16 = 1;
/// Every axis and button message.
const MASK_ALL: u32 = 0x3FFF;
const MASK_ALL_BUTTONS: u32 = 0xFFFF_FFFF;
/// The message type of a device state.
const MSG_DEVICE_STATE: u32 = u32::from_be_bytes(*b"3dSR");
/// The control message asking for the device of the client: the result
/// is the vendor (high 16 bits) and product (low 16 bits), zero for none.
const CTL_GET_DEVICE_ID: u32 = u32::from_be_bytes(*b"3did");
/// What changed, in a state record.
pub const CMD_BUTTONS: u16 = 2;
pub const CMD_AXIS: u16 = 3;
/// The state record: 48 bytes, fields packed to 2-byte boundaries.
pub const STATE_LEN: usize = 48;

type MessageFn = extern "C" fn(product: u32, message: u32, arg: *mut c_void);
type DeviceFn = extern "C" fn(product: u32);
type SetHandlers = unsafe extern "C" fn(MessageFn, DeviceFn, DeviceFn, bool) -> i16;
type Register = unsafe extern "C" fn(u32, *const u8, u16, u32) -> u16;
type SetButtonMask = unsafe extern "C" fn(u16, u32);
type Unregister = unsafe extern "C" fn(u16);
type Cleanup = unsafe extern "C" fn();
type ClientControl = unsafe extern "C" fn(u16, u32, i32, *mut i32) -> i16;

/// One state record, the fields we use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriverState {
    /// [`CMD_AXIS`], [`CMD_BUTTONS`] or another command.
    pub command: u16,
    pub raw: Raw,
    pub buttons: u32,
}

fn u16_at(b: &[u8; STATE_LEN], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

/// Parse a state record: version (0), client (2), command (4), param (6),
/// value (8), time (12), the raw report (20, 8 bytes), the buttons of
/// older drivers (28, 16 bits), the six axes (30, signed 16 bits each),
/// the device address (42) and the buttons (44, 32 bits). All in the
/// Mac's byte order, little-endian.
pub fn parse_state(b: &[u8; STATE_LEN]) -> DriverState {
    let mut raw = [0i16; 6];
    for (k, v) in raw.iter_mut().enumerate() {
        *v = u16_at(b, 30 + 2 * k) as i16;
    }
    let buttons = u32::from_le_bytes([b[44], b[45], b[46], b[47]]);
    DriverState {
        command: u16_at(b, 4),
        raw,
        buttons: if buttons == 0 {
            u32::from(u16_at(b, 28))
        } else {
            buttons
        },
    }
}

/// Where the driver's thread sends, and the state so far.
struct Shared {
    sink: Sink,
    raw: Raw,
    buttons: u32,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

extern "C" fn on_message(_product: u32, message: u32, arg: *mut c_void) {
    if message != MSG_DEVICE_STATE || arg.is_null() {
        return;
    }
    let mut b = [0u8; STATE_LEN];
    // SAFETY: for a device state message the driver passes a pointer to
    // its state record, STATE_LEN bytes long and valid for the call; we
    // copy it byte by byte, so its alignment does not matter.
    unsafe {
        std::ptr::copy_nonoverlapping(arg.cast::<u8>(), b.as_mut_ptr(), STATE_LEN);
    }
    let s = parse_state(&b);
    let Ok(mut g) = SHARED.lock() else {
        return;
    };
    let Some(sh) = g.as_mut() else {
        return;
    };
    match s.command {
        CMD_AXIS => sh.raw = s.raw,
        CMD_BUTTONS => sh.buttons = s.buttons,
        _ => return,
    }
    sh.sink.send(Event::State {
        source: Source::Driver,
        raw: sh.raw,
        buttons: sh.buttons,
    });
}

extern "C" fn on_added(_product: u32) {
    if let Ok(g) = SHARED.lock()
        && let Some(sh) = g.as_ref()
    {
        sh.sink.send(Event::Connected {
            source: Source::Driver,
            name: String::new(),
        });
    }
}

extern "C" fn on_removed(_product: u32) {
    if let Ok(g) = SHARED.lock()
        && let Some(sh) = g.as_ref()
    {
        sh.sink.send(Event::Disconnected {
            source: Source::Driver,
        });
    }
}

/// Whether the driver's client library is installed.
pub fn available() -> bool {
    Path::new(FRAMEWORK).exists()
}

/// The driver's calls, looked up once; the library stays loaded for the
/// rest of the run (the driver may call our handlers until we clean up,
/// and unloading a framework is not something macOS does reliably).
struct Api {
    set_handlers: SetHandlers,
    register: Register,
    button_mask: Option<SetButtonMask>,
    unregister: Unregister,
    cleanup: Cleanup,
    control: Option<ClientControl>,
    _lib: Library,
}

static API: OnceLock<Result<Api, String>> = OnceLock::new();

fn api() -> Result<&'static Api, String> {
    API.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn load() -> Result<Api, String> {
    // SAFETY: loading runs the library's initialisers; it is the
    // driver's own client library at its fixed install path.
    let lib = unsafe { Library::new(FRAMEWORK) }.map_err(|e| e.to_string())?;
    // SAFETY: the types are the documented signatures of these calls;
    // the copies stay valid while `lib` is loaded, which `Api` keeps in
    // a static, so for the rest of the run.
    unsafe {
        Ok(Api {
            set_handlers: *lib
                .get::<SetHandlers>(b"SetConnexionHandlers\0")
                .map_err(|e| e.to_string())?,
            register: *lib
                .get::<Register>(b"RegisterConnexionClient\0")
                .map_err(|e| e.to_string())?,
            button_mask: lib
                .get::<SetButtonMask>(b"SetConnexionClientButtonMask\0")
                .ok()
                .map(|s| *s),
            unregister: *lib
                .get::<Unregister>(b"UnregisterConnexionClient\0")
                .map_err(|e| e.to_string())?,
            cleanup: *lib
                .get::<Cleanup>(b"CleanupConnexionHandlers\0")
                .map_err(|e| e.to_string())?,
            control: lib
                .get::<ClientControl>(b"ConnexionClientControl\0")
                .ok()
                .map(|s| *s),
            _lib: lib,
        })
    }
}

/// A registered client; dropping it unregisters and stops the messages.
pub struct Client {
    id: u16,
    api: &'static Api,
}

impl Client {
    /// The device the driver has for this client: `Some(vendor << 16 |
    /// product)`, or `None` when it reports none or cannot be asked (an
    /// older driver). A registration that the driver did not take shows
    /// here as none.
    pub fn device(&self) -> Option<u32> {
        let control = self.api.control?;
        let mut result: i32 = 0;
        // SAFETY: `control` was looked up in the library, which stays
        // loaded; `id` is the id the driver gave us, and `result` lives
        // across the call.
        let err = unsafe { control(self.id, CTL_GET_DEVICE_ID, 0, &mut result) };
        (err == 0 && result != 0).then_some(result as u32)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: both were looked up in the library, which stays loaded,
        // and `id` is the id the driver gave us.
        unsafe {
            (self.api.unregister)(self.id);
            (self.api.cleanup)();
        }
        if let Ok(mut g) = SHARED.lock() {
            *g = None;
        }
    }
}

/// A Pascal string (length byte first), as the driver takes the client's
/// name, with a closing zero for drivers that read it as a C string.
fn pascal(name: &str) -> Vec<u8> {
    let bytes: Vec<u8> = name.bytes().take(254).collect();
    let mut p = Vec::with_capacity(bytes.len() + 2);
    p.push(bytes.len() as u8);
    p.extend(bytes);
    p.push(0);
    p
}

/// Register with the driver as `app_name` (the name of the program in
/// front when the puck should drive it: the executable's name). One
/// client at a time: drop the last one first to reconnect.
pub fn start(sink: Sink, app_name: &str) -> Result<Client, String> {
    if !available() {
        return Err(format!("{FRAMEWORK} is not installed"));
    }
    let api = api()?;
    {
        let mut g = SHARED.lock().map_err(|e| e.to_string())?;
        if g.is_some() {
            return Err("a driver client is already registered".into());
        }
        *g = Some(Shared {
            sink,
            raw: [0; 6],
            buttons: 0,
        });
    }
    let started = register(api, app_name);
    if started.is_err()
        && let Ok(mut g) = SHARED.lock()
    {
        *g = None;
    }
    started
}

fn register(api: &'static Api, app_name: &str) -> Result<Client, String> {
    let name = pascal(app_name);
    // SAFETY: the calls were looked up in the library, which stays
    // loaded. The handlers are `extern "C"` functions of this program
    // that live as long as it; `name` outlives the call (the driver
    // copies it). The driver calls the handlers on a thread of its own.
    let id = unsafe {
        let err = (api.set_handlers)(on_message, on_added, on_removed, true);
        if err != 0 {
            return Err(format!("SetConnexionHandlers failed ({err})"));
        }
        let id = (api.register)(SIGNATURE_WILDCARD, name.as_ptr(), MODE_TAKE_OVER, MASK_ALL);
        if id == 0 {
            (api.cleanup)();
            return Err("RegisterConnexionClient refused the client".into());
        }
        if let Some(mask) = api.button_mask {
            mask(id, MASK_ALL_BUTTONS);
        }
        id
    };
    Ok(Client { id, api })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the state record's axes sit at byte 30 as six signed
    /// little-endian 16-bit counts, the command at 4, the buttons at 44
    /// (or the older 16-bit field at 28 when that is empty). Breaks if an
    /// offset or the byte order changes; only the probe on a Mac with the
    /// driver would notice otherwise.
    #[test]
    fn state_record_offsets() {
        let mut b = [0u8; STATE_LEN];
        b[4..6].copy_from_slice(&CMD_AXIS.to_le_bytes());
        for (k, v) in [10i16, -20, 30, -40, 350, -350].iter().enumerate() {
            b[30 + 2 * k..32 + 2 * k].copy_from_slice(&v.to_le_bytes());
        }
        b[44..48].copy_from_slice(&0b11u32.to_le_bytes());
        let s = parse_state(&b);
        assert_eq!(s.command, CMD_AXIS);
        assert_eq!(s.raw, [10, -20, 30, -40, 350, -350]);
        assert_eq!(s.buttons, 3);
        b[44..48].copy_from_slice(&[0; 4]);
        b[28..30].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(parse_state(&b).buttons, 2);
        assert_eq!(pascal("murmelcraft")[0], 11);
        assert_eq!(MSG_DEVICE_STATE, 0x3364_5352);
        assert_eq!(CTL_GET_DEVICE_ID, 0x3364_6964);
    }
}
