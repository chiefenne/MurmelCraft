//! Phases of reading and opening a mesh. Readers and the engine mark
//! their phases with [`span`]; `murmel bench` records how long each takes
//! ([`record`]; nothing is recorded otherwise, so a mark costs one atomic
//! load), and a window that opens a mesh on another thread follows the
//! phase and can cancel it through a [`Progress`] ([`watch`], [`check`]).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::MeshError;

/// The parts of a job: the names of their [`span`]s in the order they
/// come, each with its share of the work. The shares are milliseconds of
/// a honeycomb of 1 M cells (`murmel bench run`), so the parts of a
/// reader and what follows it go in one list; how fast a computer is does
/// not matter, only how the parts compare.
pub type Parts = &'static [(&'static str, f32)];

/// Where a job is in its [`Parts`].
#[derive(Debug, Default)]
struct Plan {
    parts: Vec<(&'static str, f32)>,
    /// How many parts have begun.
    begun: usize,
}

/// The phase an opening is in, how far it is, and whether it should stop.
#[derive(Debug, Default)]
pub struct Progress {
    phase: Mutex<&'static str>,
    cancel: AtomicBool,
    /// The parts that follow the reader's own ([`Progress::before`]).
    after: Vec<(&'static str, f32)>,
    plan: Mutex<Plan>,
    /// The work done in the part running, of `total` (0: not known).
    done: AtomicU64,
    total: AtomicU64,
    /// The part counts the bytes read from its file ([`expect_bytes`]).
    bytes: AtomicBool,
}

impl Progress {
    /// A job that goes on with `after` once the reader is done.
    pub fn before(after: Parts) -> Progress {
        Progress {
            after: after.to_vec(),
            ..Progress::default()
        }
    }

    /// How far the job is, 0 to 1: the parts done by their shares, and
    /// the part running by the work it has counted ([`expect`],
    /// [`advance`]). `None` while the reader has named no parts
    /// ([`plan`]): then nobody knows.
    pub fn fraction(&self) -> Option<f32> {
        let plan = self.plan.lock().ok()?;
        let share = |p: &[(&str, f32)]| p.iter().map(|(_, s)| s).sum::<f32>();
        let all = share(&plan.parts);
        if all <= 0.0 {
            return None;
        }
        let Some(running) = plan.begun.checked_sub(1) else {
            return Some(0.0);
        };
        let (done, total) = (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        );
        let part = if total == 0 {
            0.0
        } else {
            (done as f64 / total as f64).min(1.0) as f32
        };
        Some(((share(&plan.parts[..running]) + plan.parts[running].1 * part) / all).min(1.0))
    }

    /// The parts that have not begun: none once the job is done, unless
    /// it needed fewer parts than its reader named.
    pub fn to_come(&self) -> Vec<&'static str> {
        self.plan.lock().map_or(Vec::new(), |p| {
            p.parts[p.begun..].iter().map(|(name, _)| *name).collect()
        })
    }

    /// The part `name` begins, if it is one still to come.
    fn begin(&self, name: &str) {
        let Ok(mut plan) = self.plan.lock() else {
            return;
        };
        let begun = plan.begun;
        if let Some(i) = plan.parts[begun..].iter().position(|(p, _)| *p == name) {
            plan.begun = begun + i + 1;
            self.done.store(0, Ordering::Relaxed);
            self.total.store(0, Ordering::Relaxed);
            self.bytes.store(false, Ordering::Relaxed);
        }
    }

    fn expect(&self, total: u64, bytes: bool) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        self.bytes.store(bytes, Ordering::Relaxed);
    }

    /// The phase last begun (a [`span`] name such as `read.numbers`), or
    /// "" before the first.
    pub fn phase(&self) -> &'static str {
        self.phase.lock().map_or("", |p| *p)
    }

    /// Ask the opening to stop at its next [`check`].
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

thread_local! {
    static WATCHED: RefCell<Option<Arc<Progress>>> = const { RefCell::new(None) };
}

/// Run `f` on this thread with `progress` following its phases.
pub fn watch<R>(progress: Arc<Progress>, f: impl FnOnce() -> R) -> R {
    let before = WATCHED.with(|w| w.replace(Some(progress)));
    let r = f();
    WATCHED.with(|w| *w.borrow_mut() = before);
    r
}

/// The progress this thread follows, if any: for a thread helping it,
/// which [`watch`]es it too.
pub fn watched() -> Option<Arc<Progress>> {
    WATCHED.with(|w| w.borrow().clone())
}

/// What this thread reads comes in these parts, the job's own after them
/// ([`Progress::before`]). Only the first plan of a job counts: a reader
/// that calls another one does not start it again.
pub fn plan(parts: Parts) {
    if let Some(p) = watched()
        && let Ok(mut plan) = p.plan.lock()
        && plan.parts.is_empty()
    {
        plan.parts = parts.iter().chain(&p.after).copied().collect();
    }
}

/// The part running has `total` units of work, whatever it counts with
/// [`advance`]; nothing is done yet.
pub fn expect(total: u64) {
    if let Some(p) = watched() {
        p.expect(total, false);
    }
}

/// The part running reads `total` bytes; the file readers count them
/// ([`advance_bytes`]).
pub fn expect_bytes(total: u64) {
    if let Some(p) = watched() {
        p.expect(total, true);
    }
}

/// `n` more units of the part running are done.
pub fn advance(n: u64) {
    count(n, false);
}

/// `n` more bytes are read: progress of a part that counts bytes.
pub fn advance_bytes(n: u64) {
    count(n, true);
}

fn count(n: u64, bytes: bool) {
    WATCHED.with(|w| {
        if let Some(p) = w.borrow().as_ref()
            && p.bytes.load(Ordering::Relaxed) == bytes
        {
            p.done.fetch_add(n, Ordering::Relaxed);
        }
    });
}

/// `MESH019` when the opening this thread does was cancelled.
pub fn check() -> Result<(), MeshError> {
    let stop = WATCHED.with(|w| w.borrow().as_ref().is_some_and(|p| p.cancelled()));
    if stop {
        Err(MeshError::new("MESH019", "opening the mesh was cancelled"))
    } else {
        Ok(())
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static SPANS: Mutex<Vec<(&'static str, f64)>> = Mutex::new(Vec::new());

/// A running phase; its time is recorded when it is dropped.
pub struct Span {
    name: &'static str,
    start: Option<Instant>,
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(t) = self.start {
            let ms = t.elapsed().as_secs_f64() * 1e3;
            if let Ok(mut v) = SPANS.lock() {
                v.push((self.name, ms));
            }
        }
    }
}

/// Mark a phase from now until the returned guard is dropped.
pub fn span(name: &'static str) -> Span {
    WATCHED.with(|w| {
        if let Some(p) = w.borrow().as_ref() {
            if let Ok(mut phase) = p.phase.lock() {
                *phase = name;
            }
            p.begin(name);
        }
    });
    Span {
        name,
        start: ON.load(Ordering::Relaxed).then(Instant::now),
    }
}

/// Turn recording on or off; turning it on clears what was recorded.
pub fn record(on: bool) {
    if on && let Ok(mut v) = SPANS.lock() {
        v.clear();
    }
    ON.store(on, Ordering::Relaxed);
}

/// The phases recorded since [`record`] turned recording on, in the
/// order they ended, in milliseconds.
pub fn take() -> Vec<(&'static str, f64)> {
    SPANS
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a watched thread's spans set the phase the window shows,
    /// `check` stops it once cancelled and never on another thread, and
    /// recording keeps the spans' names. A phase set on the wrong thread
    /// would show another opening's phase, a check that ignored the
    /// cancel would keep a cancelled opening running to its end.
    #[test]
    fn phases_and_cancel() {
        let p = Arc::new(Progress::default());
        let q = p.clone();
        watch(p.clone(), || {
            let _s = span("read.file");
            assert_eq!(q.phase(), "read.file");
            assert!(check().is_ok());
            q.cancel();
            assert_eq!(check().unwrap_err().code, "MESH019");
        });
        assert!(check().is_ok(), "not watched here");
        std::thread::spawn(|| assert!(check().is_ok()))
            .join()
            .unwrap();
    }

    /// Invariant: a job's fraction grows from 0 to 1 through its parts by
    /// their shares and the work counted in each, never falls (a phase
    /// that comes again, more work than was expected), and is unknown
    /// until a reader names its parts. Breaks when a phase met twice sets
    /// the level back, or when the parts after the reader are forgotten.
    #[test]
    fn the_fraction_only_grows() {
        let p = Arc::new(Progress::before(&[("after", 1.0)]));
        let at = |want: f32| {
            let f = p.fraction().unwrap();
            assert!((f - want).abs() < 1e-6, "{f} is not {want}");
        };
        watch(p.clone(), || {
            drop(span("read"));
            assert_eq!(p.fraction(), None, "no parts named yet");
            plan(&[("read", 2.0), ("link", 1.0)]);
            plan(&[("other", 9.0)]);
            at(0.0);
            drop(span("read"));
            at(0.0);
            expect(10);
            // helpers count too
            crate::par::with_threads(2, || {
                crate::par::map(5, 1, |r| advance(r.len() as u64));
            });
            at(0.25);
            advance_bytes(3);
            drop(span("read.detail"));
            at(0.25);
            advance(50);
            at(0.5);
            drop(span("link"));
            at(0.5);
            drop(span("read"));
            at(0.5);
            drop(span("after"));
            at(0.75);
            expect(1);
            advance(1);
            at(1.0);
        });
    }
}
