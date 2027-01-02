//! Export of movies (`export.movie`): the camera turning about its target,
//! a clip plane sweeping through the mesh, or a flight through saved views
//! (the motions of `murmel_engine::animation`). Every frame is rendered as
//! `export.image` renders a picture (size, scale, legend, axes, lines) and
//! written as PNG frames, a GIF or an MP4.
//!
//! Decided by the maintainer on a card (2026-11-24, "GIF built in, MP4 via
//! ffmpeg"): PNG frames and GIF are written in Rust (the `gif` crate, MIT
//! OR Apache-2.0, with `color_quant`, MIT). MP4 (H.264) pipes the frames
//! to the ffmpeg installed on the machine, which MurmelCraft neither links
//! nor ships; without one the call says how to install it (EXPORT002).
//!
//! A front end that wants a progress bar and a Cancel button runs the call
//! inside [`with_progress`] on a thread of its own; a ray-traced
//! `export.image` takes the same.
//!
//! A ray-traced movie can take hours, so each of its frames is kept as it
//! is done ([`Kept`]), and the same call goes on where a stopped one
//! ended (the maintainer's plan of 2027-01-01, LQ-10).

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;

use murmel_engine::Session;
use murmel_engine::animation::{self, Frame, MAX_FRAMES};
use murmel_engine::ride::Way;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::export::{self, Look};
use crate::tools::{camera_json, finite, object, parse, plane_index};
use crate::{Diagnostic, Run};

/// Length of a turn or a sweep when none is given, in seconds.
pub const SECONDS: f64 = 6.0;
/// Seconds at each saved view, and of each flight between two.
pub const HOLD: f64 = 0.5;
pub const TRAVEL: f64 = 2.0;
/// Longest movie and flight, in seconds.
const MAX_SECONDS: f64 = 1200.0;
const MAX_STEP: f64 = 60.0;
/// NeuQuant's speed for GIF palettes (1 best, 30 fastest); 10 is the
/// crate's advice.
const GIF_SPEED: i32 = 10;

// ---- progress and cancel -------------------------------------------------

/// How far a movie is, and a request to stop it: shared between the
/// thread that makes the movie and the window that shows its progress.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    /// How far the frame being ray traced is, in thousandths.
    part: AtomicUsize,
    /// Frames taken over from a movie stopped before.
    kept: AtomicUsize,
    cancel: AtomicBool,
}

impl Progress {
    /// Frames rendered and written so far.
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    /// Frames of the movie (0 until the call has worked them out).
    pub fn total(&self) -> usize {
        self.total.load(Ordering::Relaxed)
    }

    /// Frames taken over from the same movie stopped before.
    pub fn kept(&self) -> usize {
        self.kept.load(Ordering::Relaxed)
    }

    /// Frames done and the part of the one being ray traced.
    pub fn reached(&self) -> f64 {
        self.done() as f64 + self.part.load(Ordering::Relaxed) as f64 / 1000.0
    }

    /// Say that `share` (0 to 1) of a ray-traced picture is there, in
    /// thousandths; false once it is to stop.
    pub(crate) fn share(&self, share: f32) -> bool {
        self.total.store(1000, Ordering::Relaxed);
        let done = (share.clamp(0.0, 1.0) * 1000.0) as usize;
        self.done.store(done, Ordering::Relaxed);
        !self.cancelled()
    }

    /// Ask the movie to stop before its next frame (EXPORT006).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

thread_local! {
    static PROGRESS: RefCell<Option<Arc<Progress>>> = const { RefCell::new(None) };
}

/// Clears the progress of this thread when the call ends, even by a panic.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        PROGRESS.with(|c| *c.borrow_mut() = None);
    }
}

/// Run `f` (a call of `export.movie` on this thread) with `p` counting its
/// frames and taking its Cancel.
pub fn with_progress<R>(p: Arc<Progress>, f: impl FnOnce() -> R) -> R {
    PROGRESS.with(|c| *c.borrow_mut() = Some(p));
    let _reset = Reset;
    f()
}

pub(crate) fn progress() -> Arc<Progress> {
    PROGRESS.with(|c| c.borrow().clone()).unwrap_or_default()
}

// ---- input ---------------------------------------------------------------

/// What moves in the movie.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    /// The camera turns about the vertical axis through its target.
    Orbit,
    /// A clip plane sweeps through the mesh.
    Clip,
    /// The camera flies through saved views.
    Views,
    /// The steps of the open time series, one after the other.
    Series,
    /// The ride along a streamline as it is set, stops included
    /// (docs/streamline-ride.md).
    Ride,
}

impl Motion {
    pub const ALL: [Motion; 5] = [
        Motion::Orbit,
        Motion::Clip,
        Motion::Views,
        Motion::Series,
        Motion::Ride,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Motion::Orbit => "orbit",
            Motion::Clip => "clip",
            Motion::Views => "views",
            Motion::Series => "series",
            Motion::Ride => "ride",
        }
    }
}

/// The file a movie is written as.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Mp4,
    Gif,
    /// A folder of PNG frames (`frame-00001.png`, …).
    Png,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Mp4, Format::Gif, Format::Png];

    /// The format a path asks for: `.mp4` or `.gif`, else a folder of PNG
    /// frames.
    pub fn of(path: &Path) -> Format {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        match ext.as_deref() {
            Some("mp4") => Format::Mp4,
            Some("gif") => Format::Gif,
            _ => Format::Png,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Mp4 => "mp4",
            Format::Gif => "gif",
            Format::Png => "png",
        }
    }
}

fn thirty() -> f64 {
    30.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportMovie {
    path: PathBuf,
    format: Option<Format>,
    motion: Motion,
    seconds: Option<f64>,
    #[serde(default = "thirty")]
    fps: f64,
    degrees: Option<f64>,
    plane: Option<u32>,
    from: Option<f64>,
    to: Option<f64>,
    views: Option<Vec<String>>,
    hold: Option<f64>,
    travel: Option<f64>,
    readout: Option<bool>,
}

/// `x` when it lies in `lo..=hi` (above `lo` when `open`), else EXPORT001.
fn within(x: f64, lo: f64, hi: f64, open: bool, what: &str) -> Result<f64, Diagnostic> {
    let above = if open { x > lo } else { x >= lo };
    if x.is_finite() && above && x <= hi {
        Ok(x)
    } else {
        let from = if open { "above" } else { "from" };
        Err(Diagnostic::new(
            "EXPORT001",
            format!("{what} {x} is outside {from} {lo} to {hi}"),
        ))
    }
}

/// Refuse the fields of another motion, so a mistyped call is not
/// silently a different movie.
fn only_for(i: &ExportMovie) -> Result<(), Diagnostic> {
    use Motion::{Clip, Orbit, Ride, Series, Views};
    let given: [(&str, bool, &[Motion]); 9] = [
        ("seconds", i.seconds.is_some(), &[Orbit, Clip]),
        ("degrees", i.degrees.is_some(), &[Orbit]),
        ("plane", i.plane.is_some(), &[Clip]),
        ("from", i.from.is_some(), &[Clip, Series]),
        ("to", i.to.is_some(), &[Clip, Series]),
        ("views", i.views.is_some(), &[Views]),
        ("hold", i.hold.is_some(), &[Views, Series]),
        ("travel", i.travel.is_some(), &[Views]),
        ("readout", i.readout.is_some(), &[Ride]),
    ];
    for (name, set, motions) in given {
        if set && !motions.contains(&i.motion) {
            let names: Vec<&str> = motions.iter().map(|m| m.name()).collect();
            return Err(Diagnostic::new(
                "TOOL002",
                format!("{name} is for motion {}", names.join(" or ")),
            ));
        }
    }
    Ok(())
}

fn too_long(n: usize) -> Result<(), Diagnostic> {
    if n > MAX_FRAMES {
        Err(Diagnostic::new(
            "EXPORT001",
            format!("{n} frames are more than the {MAX_FRAMES} a movie may have"),
        ))
    } else {
        Ok(())
    }
}

/// The frames of the movie `i` asks for, and the motion as the result
/// reports it; what changes beside the camera and the clip plane.
type Frames = (Vec<Frame>, Value, Steps);

/// What a frame shows beside its camera and clip plane.
enum Steps {
    Still,
    /// The series entry of each frame.
    Series(Vec<usize>),
    /// The seconds after the start of the ride of each frame.
    Ride(Box<Way>, Vec<f64>),
}

fn frames(i: &ExportMovie, s: &mut Session, fps: f64) -> Result<Frames, Diagnostic> {
    match i.motion {
        Motion::Series => return series_frames(i, s, fps),
        Motion::Ride => return ride_frames(s, fps),
        _ => {}
    }
    let (f, v) = moves(i, s, fps)?;
    Ok((f, v, Steps::Still))
}

/// The ride as it is set, from its start to its end. The stops take their
/// seconds, also those of a ride that waits at them in the window.
fn ride_frames(s: &mut Session, fps: f64) -> Result<Frames, Diagnostic> {
    let Some(ride) = s.display.ride.clone() else {
        return Err(Diagnostic::new(
            "RIDE001",
            "motion ride needs a ride; set one with ride.set",
        ));
    };
    let way = s.ride_way().map_err(|e| Diagnostic::new("RIDE003", e))?;
    let line = way.timeline.clone();
    let n = animation::frame_count(line.total, fps);
    too_long(n)?;
    // The first frame is the start and the last the end.
    let step = line.total / (n.max(2) - 1) as f64;
    let times: Vec<f64> = (0..n).map(|k| k as f64 * step).collect();
    let frames = times
        .iter()
        .map(|t| {
            let m = line.at(*t);
            Frame {
                camera: way.path.camera(m.share, &ride.how, m.turn, m.circle),
                clip: None,
            }
        })
        .collect();
    let report = json!({
        "kind": "ride",
        "seconds": line.total,
        "seconds_moving": line.moving,
        "length": way.path.length,
        "stops": (0..ride.stops.len())
            .map(|k| json!({
                "stop": k + 1,
                "time": line.stop_from(k),
                "seconds": line.stop_seconds(k),
            }))
            .collect::<Vec<_>>(),
        "object": ride.object.shown,
    });
    Ok((frames, report, Steps::Ride(Box::new(way), times)))
}

/// Each step of the open series from `from` to `to` (steps; default the
/// first and the last) held `hold` seconds (default one step of the
/// player's rate), the camera still.
fn series_frames(i: &ExportMovie, s: &Session, fps: f64) -> Result<Frames, Diagnostic> {
    let r = s.series.as_ref().ok_or_else(|| {
        Diagnostic::new(
            "SERIES002",
            "motion series needs an open time series; open one with series.open",
        )
    })?;
    let index = |x: Option<f64>, end: usize| -> Result<usize, Diagnostic> {
        let Some(x) = x else {
            return Ok(end);
        };
        let st = finite(x, "from/to")?;
        let k = (st >= 0.0 && st.fract() == 0.0)
            .then(|| r.index_of_step(st as u64))
            .flatten();
        k.ok_or_else(|| {
            Diagnostic::new(
                "SERIES003",
                format!(
                    "the series has no step {st}; its steps run from {} to {}",
                    r.entries[0].step,
                    r.entries[r.len() - 1].step
                ),
            )
        })
    };
    let from = index(i.from, 0)?;
    let to = index(i.to, r.len() - 1)?;
    let hold = within(
        i.hold.unwrap_or(1.0 / r.playback.rate),
        0.0,
        MAX_STEP,
        true,
        "hold",
    )?;
    let each = animation::frame_count(hold, fps);
    let order: Vec<usize> = if from <= to {
        (from..=to).collect()
    } else {
        (to..=from).rev().collect()
    };
    too_long(order.len().saturating_mul(each))?;
    let entries: Vec<usize> = order
        .iter()
        .flat_map(|&k| std::iter::repeat_n(k, each))
        .collect();
    let still = Frame {
        camera: s.camera.clone(),
        clip: None,
    };
    Ok((
        vec![still; entries.len()],
        json!({"kind": "series", "from": r.entries[from].step, "to": r.entries[to].step, "steps": order.len(), "hold": hold}),
        Steps::Series(entries),
    ))
}

/// The frames of a camera or clip motion.
fn moves(i: &ExportMovie, s: &Session, fps: f64) -> Result<(Vec<Frame>, Value), Diagnostic> {
    let seconds = || {
        within(
            i.seconds.unwrap_or(SECONDS),
            0.0,
            MAX_SECONDS,
            true,
            "seconds",
        )
    };
    match i.motion {
        Motion::Orbit => {
            let degrees = within(
                i.degrees.unwrap_or(360.0),
                -3600.0,
                3600.0,
                false,
                "degrees",
            )?;
            let n = animation::frame_count(seconds()?, fps);
            too_long(n)?;
            Ok((
                animation::orbit(&s.camera, degrees, n),
                json!({"kind": "orbit", "degrees": degrees}),
            ))
        }
        Motion::Clip => {
            let k = plane_index(s, i.plane)?.ok_or_else(|| {
                Diagnostic::new(
                    "EXPORT005",
                    "there is no clip plane to sweep; add one with clip.set",
                )
            })?;
            let bounds = s
                .mesh
                .as_ref()
                .map(|m| m.mesh.bounds())
                .unwrap_or_else(murmel_mesh::Bounds::empty);
            let (_, [lo, hi]) = s.display.clips[k].offset(&bounds);
            // From the end where the plane cuts nothing to the end where
            // it cuts everything.
            let from = finite(i.from.unwrap_or(hi), "from")?;
            let to = finite(i.to.unwrap_or(lo), "to")?;
            let n = animation::frame_count(seconds()?, fps);
            too_long(n)?;
            Ok((
                animation::clip_sweep(&s.camera, k, from, to, n),
                json!({"kind": "clip", "plane": k + 1, "from": from, "to": to, "range": [lo, hi]}),
            ))
        }
        Motion::Views => {
            let names: Vec<String> = match &i.views {
                Some(v) => v.clone(),
                None => s.display.views.iter().map(|v| v.name.clone()).collect(),
            };
            let cameras = names
                .iter()
                .map(|n| {
                    s.display.view(n).map(|v| v.camera.clone()).ok_or_else(|| {
                        Diagnostic::new(
                            "EXPORT005",
                            format!("there is no saved view {n:?}; views.list names them"),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            if cameras.len() < 2 {
                return Err(Diagnostic::new(
                    "EXPORT005",
                    format!(
                        "a flight needs two saved views or more, and has {}; save views with views.save",
                        cameras.len()
                    ),
                ));
            }
            let hold = within(i.hold.unwrap_or(HOLD), 0.0, MAX_STEP, false, "hold")?;
            let travel = within(i.travel.unwrap_or(TRAVEL), 0.0, MAX_STEP, true, "travel")?;
            too_long(animation::flight_count(cameras.len(), hold, travel, fps))?;
            Ok((
                animation::flight(&cameras, hold, travel, fps),
                json!({"kind": "views", "views": names, "hold": hold, "travel": travel}),
            ))
        }
        Motion::Series | Motion::Ride => Err(Diagnostic::new(
            "TOOL002",
            format!("motion {} has frames of its own", i.motion.name()),
        )),
    }
}

// ---- writers -------------------------------------------------------------

/// Where the frames go.
trait Sink {
    /// Whether frame `k` is there from the same movie stopped before, so
    /// that it is passed over.
    fn has(&mut self, _k: usize) -> bool {
        false
    }
    fn frame(&mut self, rgba: &[u8]) -> Result<(), Diagnostic>;
    /// Close the movie; the encoder that wrote it.
    fn finish(self: Box<Self>) -> Result<String, Diagnostic>;
    /// Stop after a failure or a Cancel, and remove a half-written file.
    fn abandon(self: Box<Self>);
}

fn write_err(path: &Path, e: impl std::fmt::Display) -> Diagnostic {
    Diagnostic::new("EXPORT004", format!("{}: {e}", path.display()))
}

/// A folder of PNG frames, `frame-00001.png` and on (five digits hold
/// [`MAX_FRAMES`]).
struct PngFrames {
    dir: PathBuf,
    width: u32,
    height: u32,
    written: usize,
}

impl PngFrames {
    fn new(dir: &Path, width: u32, height: u32) -> Result<Self, Diagnostic> {
        std::fs::create_dir_all(dir).map_err(|e| write_err(dir, e))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            width,
            height,
            written: 0,
        })
    }

    fn name(k: usize) -> String {
        format!("frame-{:05}.png", k + 1)
    }
}

impl Sink for PngFrames {
    fn frame(&mut self, rgba: &[u8]) -> Result<(), Diagnostic> {
        let path = self.dir.join(Self::name(self.written));
        murmel_render::write_png_with(&path, self.width, self.height, rgba, None)
            .map_err(|e| Diagnostic::new("EXPORT004", e.message))?;
        self.written += 1;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<String, Diagnostic> {
        Ok("png".into())
    }

    fn abandon(self: Box<Self>) {
        // The frames written stay: each is a whole picture, and the
        // diagnostic says how far the movie got.
    }
}

/// Opens the file of a movie.
type Opening = Box<dyn FnOnce() -> Result<Box<dyn Sink>, Diagnostic>>;

/// The name of the note beside the frames of a ray-traced movie that says
/// what they show.
const NOTE: &str = "movie.json";

/// The frames of a ray-traced movie, kept as PNG files while it is made:
/// in the folder asked for, or in `<movie>.frames` beside a GIF or MP4,
/// which is written from them at the end. A note beside them says all
/// that makes the movie (the session, the look, the motion); only frames
/// under the very same note are taken over.
struct Kept {
    frames: PngFrames,
    /// The movie written from the frames; `None`: the frames are it.
    movie: Option<Opening>,
    /// The frames there when the movie started.
    there: Vec<bool>,
}

impl Kept {
    fn new(
        dir: &Path,
        size: [u32; 2],
        note: &Value,
        n: usize,
        movie: Option<Opening>,
    ) -> Result<Self, Diagnostic> {
        let frames = PngFrames::new(dir, size[0], size[1])?;
        let text = serde_json::to_string_pretty(note).map_err(|e| write_err(dir, e))?;
        let noted = dir.join(NOTE);
        let old = std::fs::read_to_string(&noted).ok();
        let same = old.as_ref() == Some(&text);
        let at = |k: usize| dir.join(PngFrames::name(k));
        if !same {
            // Frames of another movie that stood under a note of ours.
            if old.is_some() {
                for k in (0..MAX_FRAMES).take_while(|k| at(*k).exists()) {
                    std::fs::remove_file(at(k)).map_err(|e| write_err(&at(k), e))?;
                }
            }
            std::fs::write(&noted, text).map_err(|e| write_err(&noted, e))?;
        }
        Ok(Self {
            frames,
            movie,
            there: (0..n).map(|k| same && at(k).exists()).collect(),
        })
    }
}

impl Sink for Kept {
    fn has(&mut self, k: usize) -> bool {
        let there = self.there.get(k) == Some(&true);
        if there {
            self.frames.written = k + 1;
        }
        there
    }

    fn frame(&mut self, rgba: &[u8]) -> Result<(), Diagnostic> {
        // Whole or not at all: a frame is taken over by its name.
        let path = self.frames.dir.join(PngFrames::name(self.frames.written));
        let part = path.with_extension("part");
        murmel_render::write_png_with(&part, self.frames.width, self.frames.height, rgba, None)
            .map_err(|e| Diagnostic::new("EXPORT004", e.message))?;
        std::fs::rename(&part, &path).map_err(|e| write_err(&path, e))?;
        self.frames.written += 1;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<String, Diagnostic> {
        let dir = &self.frames.dir;
        let noted = dir.join(NOTE);
        let Some(open) = self.movie else {
            std::fs::remove_file(&noted).map_err(|e| write_err(&noted, e))?;
            return Ok("png".into());
        };
        let names: Vec<PathBuf> = (0..self.frames.written)
            .map(|k| dir.join(PngFrames::name(k)))
            .collect();
        let mut movie = open()?;
        let fed = names.iter().try_for_each(|f| {
            let (_, _, rgba) =
                murmel_render::read_png(f).map_err(|e| Diagnostic::new("EXPORT004", e))?;
            movie.frame(&rgba)
        });
        if let Err(d) = fed {
            movie.abandon();
            return Err(d);
        }
        let encoder = movie.finish()?;
        // The movie is there; what it was made from goes, and the folder
        // with it unless something else lies in it.
        for f in names.iter().chain([&noted]) {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_dir(dir);
        Ok(encoder)
    }

    fn abandon(self: Box<Self>) {
        // The frames stay for the same movie started again; the movie's
        // own file was not begun.
    }
}

/// The folder the frames of a ray-traced movie are kept in.
fn kept_in(path: &Path, format: Format) -> PathBuf {
    if format == Format::Png {
        return path.to_path_buf();
    }
    let mut s = path.as_os_str().to_owned();
    s.push(".frames");
    s.into()
}

/// An animated GIF that loops, a palette of up to 256 colours per frame
/// (NeuQuant when a frame has more).
struct Gif {
    path: PathBuf,
    enc: gif::Encoder<BufWriter<File>>,
    width: u16,
    height: u16,
    /// Hundredths of a second per frame.
    delay: u16,
    transparent: bool,
}

/// GIF times frames in hundredths of a second, and players show delays
/// under two hundredths slower, so a GIF plays at most 50 frames a second.
pub fn gif_delay(fps: f64) -> u16 {
    (100.0 / fps).round().clamp(2.0, 100.0) as u16
}

impl Gif {
    fn new(
        path: &Path,
        width: u32,
        height: u32,
        fps: f64,
        transparent: bool,
    ) -> Result<Self, Diagnostic> {
        let (w, h) = (
            u16::try_from(width).map_err(|e| write_err(path, e))?,
            u16::try_from(height).map_err(|e| write_err(path, e))?,
        );
        let file = File::create(path).map_err(|e| write_err(path, e))?;
        let mut enc =
            gif::Encoder::new(BufWriter::new(file), w, h, &[]).map_err(|e| write_err(path, e))?;
        enc.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| write_err(path, e))?;
        Ok(Self {
            path: path.to_path_buf(),
            enc,
            width: w,
            height: h,
            delay: gif_delay(fps),
            transparent,
        })
    }
}

impl Sink for Gif {
    fn frame(&mut self, rgba: &[u8]) -> Result<(), Diagnostic> {
        let mut px = rgba.to_vec();
        let mut f = gif::Frame::from_rgba_speed(self.width, self.height, &mut px, GIF_SPEED);
        f.delay = self.delay;
        if self.transparent {
            // Clear each frame before the next, or the earlier frames
            // show through its transparent pixels.
            f.dispose = gif::DisposalMethod::Background;
        }
        self.enc
            .write_frame(&f)
            .map_err(|e| write_err(&self.path, e))
    }

    fn finish(self: Box<Self>) -> Result<String, Diagnostic> {
        let path = self.path.clone();
        let done = self
            .enc
            .into_inner()
            .map_err(|e| write_err(&path, e))
            .and_then(|mut w| w.flush().map_err(|e| write_err(&path, e)));
        if let Err(d) = done {
            let _ = std::fs::remove_file(&path);
            return Err(d);
        }
        Ok("gif".into())
    }

    fn abandon(self: Box<Self>) {
        let path = self.path.clone();
        drop(self);
        let _ = std::fs::remove_file(path);
    }
}

/// The ffmpeg to call for MP4: the file `MURMEL_FFMPEG` names when set
/// (`var`), else the first `ffmpeg` on `PATH` (`path`) or in Homebrew's
/// folders, since a Mac app started from the Finder does not see the
/// shell's PATH.
pub fn find_ffmpeg(var: Option<OsString>, path: Option<OsString>) -> Result<PathBuf, Diagnostic> {
    if let Some(v) = var.filter(|v| !v.is_empty()) {
        let p = PathBuf::from(v);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(Diagnostic::new(
                "EXPORT002",
                format!("MURMEL_FFMPEG names {}, which is not a file", p.display()),
            ))
        };
    }
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut dirs: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.into_iter()
        .map(|d| d.join(exe))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            Diagnostic::new(
                "EXPORT002",
                "MP4 needs ffmpeg, which was not found on PATH, in /opt/homebrew/bin or in /usr/local/bin",
            )
        })
}

/// The video encoder to ask `ffmpeg` for, best first: x264, Apple's
/// VideoToolbox H.264, else ffmpeg's own MPEG-4 part 2.
fn pick_encoder(ffmpeg: &Path) -> Result<&'static str, Diagnostic> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| Diagnostic::new("EXPORT003", format!("{}: {e}", ffmpeg.display())))?;
    let list = String::from_utf8_lossy(&out.stdout);
    let has = |name: &str| {
        list.lines()
            .any(|l| l.split_whitespace().nth(1) == Some(name))
    };
    Ok(["libx264", "h264_videotoolbox", "mpeg4"]
        .into_iter()
        .find(|e| has(e))
        .unwrap_or("mpeg4"))
}

/// The arguments of ffmpeg: raw RGBA frames on stdin, an MP4 that plays
/// everywhere (yuv420p, BT.709, the index at the front) at `path`.
pub fn ffmpeg_args(path: &Path, width: u32, height: u32, fps: f64, encoder: &str) -> Vec<OsString> {
    let mut a: Vec<OsString> = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{width}x{height}"),
        "-framerate",
        &format!("{fps}"),
        "-i",
        "pipe:0",
        "-c:v",
        encoder,
    ]
    .map(OsString::from)
    .into();
    let quality: Vec<String> = match encoder {
        "libx264" => ["-preset", "medium", "-crf", "18"].map(String::from).into(),
        // About 0.1 bit a pixel, as a high quality stream needs.
        "h264_videotoolbox" => vec![
            "-b:v".into(),
            format!(
                "{}",
                (width as f64 * height as f64 * fps * 0.1).round() as u64
            ),
        ],
        _ => ["-q:v", "2"].map(String::from).into(),
    };
    a.extend(quality.into_iter().map(OsString::from));
    a.extend(
        [
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]
        .map(OsString::from),
    );
    // "file:" so a name like "x:y.mp4" is never read as a protocol.
    let mut out = OsString::from("file:");
    out.push(path.as_os_str());
    a.push(out);
    a
}

/// An MP4 written by ffmpeg, the frames piped to it as raw RGBA.
pub(crate) struct Ffmpeg {
    path: PathBuf,
    child: Child,
    stdin: Option<ChildStdin>,
    stderr: Option<JoinHandle<String>>,
    encoder: String,
}

impl Ffmpeg {
    pub(crate) fn start(
        ffmpeg: &Path,
        path: &Path,
        width: u32,
        height: u32,
        fps: f64,
    ) -> Result<Self, Diagnostic> {
        let encoder = pick_encoder(ffmpeg)?;
        let mut child = Command::new(ffmpeg)
            .args(ffmpeg_args(path, width, height, fps, encoder))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Diagnostic::new("EXPORT003", format!("{}: {e}", ffmpeg.display())))?;
        let stdin = child.stdin.take();
        // Read what ffmpeg says on a thread of its own, so a full pipe
        // never stops it.
        let stderr = child.stderr.take().map(|mut e| {
            std::thread::spawn(move || {
                let mut s = String::new();
                let _ = e.read_to_string(&mut s);
                s
            })
        });
        Ok(Self {
            path: path.to_path_buf(),
            child,
            stdin,
            stderr,
            encoder: encoder.into(),
        })
    }

    /// Wait for ffmpeg to end; what it said when it failed.
    fn end(&mut self) -> Result<(), String> {
        self.stdin = None;
        let status = self.child.wait();
        let said = self
            .stderr
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("{s}: {}", last_lines(&said))),
            Err(e) => Err(e.to_string()),
        }
    }

    fn failed(&mut self, why: String) -> Diagnostic {
        let _ = std::fs::remove_file(&self.path);
        Diagnostic::new(
            "EXPORT003",
            format!("ffmpeg ({}) failed: {why}", self.encoder),
        )
    }
}

/// The last few lines of what a program said, enough to tell why.
fn last_lines(s: &str) -> String {
    let lines: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(4)..].join(" / ")
}

impl Sink for Ffmpeg {
    fn frame(&mut self, rgba: &[u8]) -> Result<(), Diagnostic> {
        let wrote = match self.stdin.as_mut() {
            Some(w) => w.write_all(rgba),
            None => Ok(()),
        };
        if let Err(e) = wrote {
            // ffmpeg stopped reading: it ended, and says why.
            let why = self.end().err().unwrap_or_else(|| e.to_string());
            return Err(self.failed(why));
        }
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<String, Diagnostic> {
        match self.end() {
            Ok(()) => Ok(self.encoder.clone()),
            Err(why) => Err(self.failed(why)),
        }
    }

    fn abandon(mut self: Box<Self>) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.end();
        let _ = std::fs::remove_file(&self.path);
    }
}

// ---- the tool ------------------------------------------------------------

/// Render `frames` of `s` as `look` says into `sink`, counting them in
/// `p`; the GPU adapter used. The caller puts the camera and the clip
/// planes back.
fn stopped(k: usize, n: usize) -> Diagnostic {
    Diagnostic::new("EXPORT006", format!("cancelled after {k} of {n} frames"))
}

fn render(
    s: &mut Session,
    frames: &[Frame],
    steps: &Steps,
    look: &Look,
    sink: &mut dyn Sink,
    p: &Progress,
) -> Result<String, Diagnostic> {
    let i18n = export::i18n()?;
    let bounds = s
        .mesh
        .as_ref()
        .map(|m| m.mesh.bounds())
        .unwrap_or_else(murmel_mesh::Bounds::empty);
    murmel_render::with_offscreen(|o| {
        let mut adapter = String::new();
        for (k, f) in frames.iter().enumerate() {
            if p.cancelled() {
                return Err(stopped(k, frames.len()));
            }
            if sink.has(k) {
                p.done.store(k + 1, Ordering::Relaxed);
                p.kept.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            s.camera = f.camera.clone();
            if let Steps::Ride(way, times) = steps
                && let (Some(r), Some(t)) = (&mut s.riding, times.get(k))
            {
                // The object in front and the readout follow the ride.
                r.time = *t;
                s.ride_look(way);
            }
            if let Steps::Series(entries) = steps
                && let Some(&e) = entries.get(k)
                && s.series.as_ref().is_some_and(|r| r.current != e)
            {
                crate::series::go_to(s, e)?;
            }
            if let Some((plane, offset)) = f.clip
                && let Some(c) = s.display.clips.get_mut(plane)
            {
                c.set_offset(&bounds, offset);
                c.enabled = true;
                s.redraw();
            }
            let shot = crate::big::frame(o, s, look, &i18n, &mut |f| {
                p.part.store((f * 1000.0) as usize, Ordering::Relaxed);
                !p.cancelled()
            })
            .map_err(|d| match d.code {
                "EXPORT006" => stopped(k, frames.len()),
                _ => d,
            })?;
            sink.frame(&shot.rgba)?;
            adapter = shot.adapter;
            p.part.store(0, Ordering::Relaxed);
            p.done.store(k + 1, Ordering::Relaxed);
        }
        Ok(adapter)
    })
    .map_err(|e| Diagnostic::new(e.code, e.message))?
}

pub fn export_movie(input: Value, s: &mut Session) -> Run {
    let r = export::resolve(input, s)?;
    let x = r.look;
    let motion_asked = r.rest.clone();
    let i: ExportMovie = parse(r.rest)?;
    crate::tools::need_view(s)?;
    only_for(&i)?;
    crate::series::ensure_steps_range(s)?;
    let format = i.format.unwrap_or_else(|| Format::of(&i.path));
    let fps = within(i.fps, 1.0, 60.0, false, "fps")?;
    let (frames, motion, steps) = frames(&i, s, fps)?;
    let keep = (s.camera.clone(), s.display.clips.clone(), s.theme);
    if let Some(t) = x.theme {
        s.theme = t;
    }
    let look = Look::of(&x, s);
    s.theme = keep.2;
    let mut look = look?;
    let (mut width, mut height) = (look.width, look.height);
    // A movie's frames are drawn whole: no tiles.
    let k = look.supersample;
    if width * k > murmel_render::MAX_SIDE || height * k > murmel_render::MAX_SIDE {
        return Err(Diagnostic::new(
            "EXPORT001",
            format!(
                "movie frames of {width} x {height} at {k}x supersampling pass one render ({} pixels a side); make them smaller or sample less",
                murmel_render::MAX_SIDE
            ),
        ));
    }
    if format == Format::Mp4 {
        if look.transparent {
            return Err(Diagnostic::new(
                "EXPORT001",
                "an MP4 has no transparent background; write a GIF or PNG frames",
            ));
        }
        // H.264 in yuv420p needs even sides: an odd side loses a pixel.
        width -= width % 2;
        height -= height % 2;
        if width == 0 || height == 0 {
            return Err(Diagnostic::new(
                "EXPORT001",
                "an MP4 needs at least 2 x 2 pixels",
            ));
        }
    }
    look.width = width;
    look.height = height;
    // The time label: as a layer says, else on for motion series.
    look.time = if r.time_given {
        x.time
    } else {
        i.motion == Motion::Series
    };
    let readout = s.display.ride.as_ref().is_some_and(|r| r.how.readout);
    look.readout = i.motion == Motion::Ride && i.readout.unwrap_or(readout);
    let traced = look.trace.is_some();
    let p = progress();
    p.done.store(0, Ordering::Relaxed);
    p.total.store(frames.len(), Ordering::Relaxed);
    // What a traced movie is written with, asked for before the hours it
    // takes, and opened after them.
    let ffmpeg = (format == Format::Mp4)
        .then(|| find_ffmpeg(std::env::var_os("MURMEL_FFMPEG"), std::env::var_os("PATH")))
        .transpose()?;
    let (path, clear) = (i.path.clone(), look.transparent);
    let open: Opening = Box::new(move || {
        Ok(match (format, ffmpeg) {
            (Format::Gif, _) => Box::new(Gif::new(&path, width, height, fps, clear)?),
            (Format::Mp4, Some(f)) => Box::new(Ffmpeg::start(&f, &path, width, height, fps)?),
            _ => Box::new(PngFrames::new(&path, width, height)?),
        })
    });
    let mut sink: Box<dyn Sink> = if traced {
        let mut of = murmel_engine::session_file::SessionFile::of(s, &i.path);
        if i.motion == Motion::Series
            && let Some(r) = &mut of.series
        {
            // whichever step is shown when it is started
            r.step = 0;
        }
        let mut asked = motion_asked;
        if let Some(o) = asked.as_object_mut() {
            o.remove("path");
        }
        let note = json!({
            "format": "murmelcraft.movie-frames",
            "program": env!("CARGO_PKG_VERSION"),
            "pixels": [width, height],
            "frames": frames.len(),
            "motion": asked,
            "look": x,
            "session": serde_json::from_str::<Value>(&of.to_json()).unwrap_or_default(),
        });
        let movie = (format != Format::Png).then_some(open);
        let (dir, n) = (kept_in(&i.path, format), frames.len());
        Box::new(Kept::new(&dir, [width, height], &note, n, movie)?)
    } else {
        open()?
    };
    let shown = s.series.as_ref().map(|r| r.current);
    if let Some(t) = x.theme {
        s.theme = t;
    }
    let riding = s.riding.clone();
    let started = if matches!(steps, Steps::Ride(..)) {
        if let Some(r) = s.display.ride.as_mut() {
            r.how.readout = look.readout;
        }
        s.ride_start()
            .map(|_| ())
            .map_err(|e| Diagnostic::new("RIDE003", e))
    } else {
        Ok(())
    };
    let made = started.and_then(|_| render(s, &frames, &steps, &look, sink.as_mut(), &p));
    if let Steps::Ride(way, _) = &steps {
        if let Some(r) = s.display.ride.as_mut() {
            r.how.readout = readout;
        }
        // On the ride where it was, or off it.
        match riding {
            Some(_) => {
                s.riding = riding;
                s.ride_look(way);
            }
            None => {
                s.ride_end(true);
            }
        }
    }
    // The movie changes nothing: the camera, the planes and the theme go
    // back as they were.
    s.camera = keep.0;
    s.theme = keep.2;
    // The step shown before the movie is shown again.
    let mut made = made;
    if let Some(k) = shown
        && s.series.as_ref().is_some_and(|r| r.current != k)
        && let Err(d) = crate::series::go_to(s, k)
        && made.is_ok()
    {
        made = Err(d);
    }
    if s.display.clips != keep.1 {
        s.display.clips = keep.1;
        s.redraw();
    }
    let adapter = match made {
        Ok(a) => a,
        Err(mut d) => {
            if traced {
                d.message = format!(
                    "{}; the frames are kept in {}: start the same movie again to go on",
                    d.message,
                    kept_in(&i.path, format).display()
                );
            } else if format == Format::Png {
                d.message = format!(
                    "{}; {} frames were written to {}",
                    d.message,
                    p.done(),
                    i.path.display()
                );
            }
            sink.abandon();
            return Err(d);
        }
    };
    let encoder = sink.finish()?;
    // A GIF plays at whole hundredths of a second a frame.
    let played = match format {
        Format::Gif => 100.0 / gif_delay(fps) as f64,
        _ => fps,
    };
    Ok(json!({
        "files": [i.path],
        "format": format.name(),
        "encoder": encoder,
        "frames": frames.len(),
        "ray_traced": traced,
        "rays": look.trace.map(|t| t.samples),
        "kept": p.kept(),
        "fps": played,
        "seconds": frames.len() as f64 / played,
        "motion": motion,
        "width": width,
        "height": height,
        "scale": look.scale,
        "line_width": look.line_width,
        "transparent": look.transparent,
        "background": x.background.key(),
        "preset": r.preset,
        "legend": look.legend,
        "axes": look.axes,
        "time": look.time && s.series.is_some(),
        "readout": look.readout,
        "adapter": adapter,
        "camera": camera_json(s),
    }))
}

pub fn export_movie_schema() -> Value {
    let own = json!({
            "path": {"type": "string", "description": "The movie to write: a .mp4 or .gif file, or a folder for PNG frames (frame-00001.png, …)"},
            "format": {"enum": ["mp4", "gif", "png"], "description": "Default: from the path (.mp4, .gif), else PNG frames. MP4 needs ffmpeg installed (brew install ffmpeg)"},
            "motion": {"enum": Motion::ALL.map(Motion::name), "description": "orbit: the camera turns about the vertical axis through its target; clip: a clip plane sweeps through the mesh; views: the camera flies through saved views, easing into each; series: the steps of the open time series (series.open) one after the other, the camera still; ride: along a streamline as ride.set, ride.stop, ride.keep and ride.object say, from its start to its end, each stop for its seconds"},
            "seconds": {"type": "number", "exclusiveMinimum": 0, "maximum": MAX_SECONDS, "default": SECONDS, "description": "orbit and clip: the length of the movie"},
            "fps": {"type": "number", "minimum": 1, "maximum": 60, "default": 30, "description": "Frames a second (a GIF plays at most 50)"},
            "degrees": {"type": "number", "minimum": -3600, "maximum": 3600, "default": 360, "description": "orbit: the angle to turn; a whole turn loops without a stutter"},
            "plane": {"type": "integer", "minimum": 1, "description": "clip: the plane to sweep, counted from 1 (default: the current one)"},
            "from": {"type": "number", "description": "clip: the first offset along the plane's normal from the centre of the mesh's bounds (default: the end where the plane cuts nothing); series: the first step (default: the series' first)"},
            "to": {"type": "number", "description": "clip: the last offset (default: the end where the plane cuts everything); series: the last step (default: the series' last; before from plays backwards)"},
            "views": {"type": "array", "items": {"type": "string"}, "minItems": 2, "description": "views: the saved views to fly through, in order (default: all, in the order they were saved)"},
            "hold": {"type": "number", "minimum": 0, "maximum": MAX_STEP, "default": HOLD, "description": "views: seconds the camera stays at each view; series: seconds each step shows (above 0; default one step at the player's rate, 0.25 s)"},
            "travel": {"type": "number", "exclusiveMinimum": 0, "maximum": MAX_STEP, "default": TRAVEL, "description": "views: seconds of each flight from one view to the next"},
            "readout": {"type": "boolean", "description": "ride: draw the speed, the distance come and the field's value, bottom centre (default: as ride.set says)"},
    });
    let mut m = export::look_schema();
    export::look_extras(&mut m);
    m.insert(
        "time".into(),
        json!({"type": "boolean", "description": "Draw the time and step of the series' step shown, bottom right (default: on for motion series, else off; nothing without a series)"}),
    );
    m.insert(
        "transparent".into(),
        json!({"type": "boolean", "description": "true: background transparent (GIF and PNG frames only; older spelling); false: not transparent even if a default or preset says so"}),
    );
    if let Value::Object(o) = own {
        m.extend(o);
    }
    object(Value::Object(m), &["path", "motion"])
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Invariant: the format follows the path's extension (any case), a
    /// path without one is a folder of frames; GIF delays are whole
    /// hundredths, at least two. Breaks if `.MP4` became a folder or a
    /// 60 fps GIF a delay of 1 (which players slow down to 10).
    #[test]
    fn formats_and_gif_delays() {
        assert_eq!(Format::of(Path::new("a/b.mp4")), Format::Mp4);
        assert_eq!(Format::of(Path::new("B.GIF")), Format::Gif);
        assert_eq!(Format::of(Path::new("frames")), Format::Png);
        assert_eq!(gif_delay(30.0), 3);
        assert_eq!(gif_delay(25.0), 4);
        assert_eq!(gif_delay(60.0), 2);
        assert_eq!(gif_delay(1.0), 100);
    }

    /// Invariant: MURMEL_FFMPEG wins and must name a file (EXPORT002
    /// otherwise, never a search elsewhere); without it the PATH is
    /// searched. Breaks if a wrong MURMEL_FFMPEG fell back silently.
    #[test]
    fn finds_ffmpeg() {
        let dir = std::env::temp_dir().join(format!("murmel-ffmpeg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        });
        std::fs::write(&exe, b"").unwrap();
        let missing = dir.join("nothing-here");
        assert_eq!(
            find_ffmpeg(Some(missing.into()), Some(dir.clone().into()))
                .unwrap_err()
                .code,
            "EXPORT002"
        );
        assert_eq!(find_ffmpeg(None, Some(dir.clone().into())).unwrap(), exe);
        assert_eq!(find_ffmpeg(Some(exe.clone().into()), None).unwrap(), exe);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stand-in for ffmpeg: it lists one encoder, then runs `body`
    /// with `$out` the file it was asked to write.
    #[cfg(unix)]
    fn fake_ffmpeg(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let exe = dir.join(name);
        let script = format!(
            "#!/bin/sh\ncase \"$*\" in *-encoders*) echo ' V..... mpeg4  MPEG-4 part 2'; exit 0;; esac\nfor a; do out=$a; done\nout=${{out#file:}}\n{body}\n"
        );
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        exe
    }

    /// Invariant: the frames reach ffmpeg whole and in order, its encoder
    /// is reported, and when it fails the call says what it printed and
    /// leaves no half-written file. Runs everywhere with a stand-in for
    /// ffmpeg; breaks when frames are lost in the pipe or a failure of
    /// ffmpeg passes as success.
    #[cfg(unix)]
    #[test]
    fn frames_reach_ffmpeg() {
        let dir = std::env::temp_dir().join(format!("murmel-fake-ffmpeg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("m.mp4");
        let good = fake_ffmpeg(&dir, "good", "cat > \"$out\"");
        let mut f = Box::new(Ffmpeg::start(&good, &out, 4, 2, 30.0).unwrap());
        let frame = |k: u8| vec![k; 4 * 2 * 4];
        f.frame(&frame(1)).unwrap();
        f.frame(&frame(2)).unwrap();
        assert_eq!(f.finish().unwrap(), "mpeg4");
        assert_eq!(std::fs::read(&out).unwrap(), [frame(1), frame(2)].concat());

        let bad = fake_ffmpeg(
            &dir,
            "bad",
            "cat > \"$out\"; echo 'Unknown encoder' >&2; exit 1",
        );
        let mut f = Box::new(Ffmpeg::start(&bad, &out, 4, 2, 30.0).unwrap());
        f.frame(&frame(1)).unwrap();
        let d = f.finish().unwrap_err();
        assert_eq!(d.code, "EXPORT003");
        assert!(d.message.contains("Unknown encoder"), "{}", d.message);
        assert!(!out.exists(), "a failed MP4 stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant: the MP4 is H.264 in yuv420p tagged BT.709 with the index
    /// at the front, the frames read as raw RGBA of the picture's size,
    /// and the output named with "file:". Breaks when an argument goes
    /// that QuickTime or browsers need.
    #[test]
    fn ffmpeg_arguments() {
        let a: Vec<String> = ffmpeg_args(Path::new("/tmp/m.mp4"), 640, 360, 30.0, "libx264")
            .into_iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        let after = |k: &str| a[a.iter().position(|x| x == k).unwrap() + 1].clone();
        assert_eq!(after("-pix_fmt"), "rgba");
        assert_eq!(after("-s"), "640x360");
        assert_eq!(after("-framerate"), "30");
        assert_eq!(after("-c:v"), "libx264");
        assert!(after("-vf").ends_with("format=yuv420p"));
        assert_eq!(after("-movflags"), "+faststart");
        assert_eq!(a.last().unwrap(), "file:/tmp/m.mp4");
    }
}
