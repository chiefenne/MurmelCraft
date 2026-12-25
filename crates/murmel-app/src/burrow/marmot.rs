//! The marmot itself, a handful of round solids about one unit tall. It
//! stands on z = 0 and looks along -y.

use glam::{DAffine3, DVec3};
use murmel_engine::theme::BurrowTokens;

use super::scene::Scene;
use crate::style::color;

/// What its arms do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arms {
    /// Folded on the belly, as a marmot on watch holds them.
    Rest,
    /// Thrown up.
    Up,
    /// One paw points ahead.
    Point,
}

pub fn draw(s: &mut Scene, at: DAffine3, arms: Arms, look: f64, t: &BurrowTokens) {
    let (fur, dark, light, nose) = (
        color(t.fur),
        color(t.fur_dark),
        color(t.fur_light),
        color(t.nose),
    );
    // tail and feet
    s.ball(at, [0.0, 0.26, 0.08], [0.06, 0.17, 0.05], dark, 6);
    for x in [-1.0, 1.0] {
        s.ball(at, [0.12 * x, -0.13, 0.04], [0.07, 0.12, 0.045], dark, 5);
    }
    // body and belly
    s.ball(at, [0.0, 0.0, 0.36], [0.22, 0.19, 0.34], fur, 10);
    s.ball(at, [0.0, -0.055, 0.34], [0.165, 0.16, 0.26], light, 9);
    // the head turns about the neck
    let head = at
        * DAffine3::from_translation(DVec3::new(0.0, 0.0, 0.78))
        * DAffine3::from_rotation_z(look);
    s.ball(head, [0.0, -0.03, 0.0], [0.155, 0.165, 0.14], fur, 9);
    s.ball(head, [0.0, 0.0, 0.05], [0.14, 0.13, 0.10], dark, 7);
    s.ball(head, [0.0, -0.15, -0.04], [0.105, 0.09, 0.075], light, 7);
    s.ball(head, [0.0, -0.235, -0.01], [0.034, 0.024, 0.026], nose, 5);
    s.block(
        head,
        [-0.03, -0.235, -0.135],
        [0.03, -0.215, -0.085],
        color(t.tooth),
        None,
    );
    for x in [-1.0, 1.0] {
        s.ball(
            head,
            [0.085 * x, -0.155, 0.045],
            [0.022, 0.02, 0.026],
            nose,
            5,
        );
        s.ball(
            head,
            [0.125 * x, -0.0, 0.105],
            [0.042, 0.026, 0.045],
            fur,
            5,
        );
    }
    for x in [-1.0, 1.0] {
        let shoulder = [0.17 * x, -0.06, 0.54];
        let paw = match arms {
            Arms::Rest => [0.06 * x, -0.23, 0.44],
            Arms::Up => [0.31 * x, -0.08, 0.86],
            Arms::Point if x < 0.0 => [-0.16, -0.46, 0.56],
            Arms::Point => [0.06, -0.23, 0.44],
        };
        s.bar(at, shoulder, paw, 0.058, 0.038, fur);
        s.ball(at, paw, [0.045, 0.045, 0.045], dark, 5);
    }
}
