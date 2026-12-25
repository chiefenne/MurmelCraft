//! The plain ring for those who switch the beer glass off.

use egui::{Color32, Painter, Pos2, Rect, Stroke};

use crate::{Look, Shown};

/// Part of a turn the ring shows while nobody knows how far the work is.
const SLIDER: f32 = 0.28;

/// Paint the ring into `rect`: it closes with the progress, turns while
/// that is unknown, and opens again in red when the work failed.
pub fn ring(painter: &Painter, rect: Rect, s: &Shown, look: &Look) {
    let width = (rect.height() * 0.11).max(2.0);
    let radius = rect.width().min(rect.height()) / 2.0 - width;
    let fade = |c: Color32| c.gamma_multiply(s.alpha);
    let arc = |from: f32, part: f32| -> Vec<Pos2> {
        let n = (part * 64.0).ceil().max(1.0) as usize;
        (0..=n)
            .map(|k| {
                let turn = from + part * k as f32 / n as f32 - 0.25;
                rect.center() + radius * egui::Vec2::angled(turn * std::f32::consts::TAU)
            })
            .collect()
    };
    painter.line(arc(0.0, 1.0), Stroke::new(width, fade(look.ring_track)));
    let (from, part) = if s.known {
        (0.0, s.level)
    } else {
        (s.level, SLIDER)
    };
    let c = if s.red > 0.0 {
        look.ring_failed
    } else {
        look.ring
    };
    if part > 0.0 {
        painter.line(arc(from, part), Stroke::new(width, fade(c)));
    }
}
