//! How evenly pictures follow each other, in steps of the screen. `eng-view --pace`.

use super::share;
use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode, WindowResolution},
};

/// Pictures that took longer than this many steps are counted together.
const MOST_STEPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Wait for the screen, as the game does.
    pub waits: bool,
    /// Fill the screen. The picture then has the screen's size.
    pub full: bool,
    /// Pixels of the window otherwise.
    pub size: (u32, u32),
}

impl Pace {
    pub(crate) fn set_up(self, window: &mut Window) {
        window.resolution = WindowResolution::new(self.size.0, self.size.1).with_scale_factor_override(1.0);
        window.present_mode = if self.waits { PresentMode::Fifo } else { PresentMode::AutoNoVsync };
        if self.full {
            // Not the current screen: a window that isn't there yet has none.
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Primary);
            window.resizable = true;
        }
    }

    /// `frames` are milliseconds, sorted. `rate` is how many pictures the screen shows per second.
    pub(super) fn describe(self, frames: &[f32], (wide, high): (u32, u32), rate: Option<f32>) -> String {
        if frames.is_empty() {
            return String::new();
        }
        let waits = if self.waits { "waiting for the screen" } else { "not waiting" };
        let place = if self.full { "full screen" } else { "window" };
        let mut text = format!(
            "pace, {waits}, {place}, {wide} x {high}: middle {:.1} ms, slowest 1 % from {:.1} ms; ",
            share(frames, 0.5),
            share(frames, 0.99),
        );
        text += &match rate {
            Some(rate) => {
                let [one, two, three, four, more] = steps(frames, rate);
                format!(
                    "of {} pictures {one} took 1 step of {:.2} ms, {two} took 2, {three} took 3, {four} took 4, {more} more",
                    frames.len(),
                    1000.0 / rate
                )
            }
            None => "steps unknown, because the screen's rate is".into(),
        };
        text + "\n  From one picture handed over to the next. When the screen showed it, nobody tells us.\n"
    }
}

/// How many pictures took 1, 2, 3, 4 and more steps of the screen, each rounded to the nearest.
fn steps(frames: &[f32], rate: f32) -> [usize; MOST_STEPS + 1] {
    let mut counts = [0; MOST_STEPS + 1];
    for frame in frames {
        let steps = (frame * rate / 1000.0).round() as usize;
        counts[steps.clamp(1, MOST_STEPS + 1) - 1] += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_counted_by_steps_of_the_screen() {
        assert_eq!(steps(&[2.0, 8.3, 16.0, 17.5, 25.0, 33.0, 60.0, 900.0], 120.0), [2, 2, 1, 1, 2]);
    }

    #[test]
    fn a_line_says_how_it_was_measured() {
        let pace = Pace { waits: true, full: true, size: (64, 64) };
        let text = pace.describe(&[16.7, 16.7, 25.0], (3456, 2234), Some(120.0));
        assert!(text.contains("waiting for the screen, full screen, 3456 x 2234: middle 16.7 ms"), "{text}");
        assert!(text.contains("of 3 pictures 0 took 1 step of 8.33 ms, 2 took 2, 1 took 3"), "{text}");
        assert!(pace.describe(&[16.7], (64, 64), None).contains("steps unknown"));
        assert!(pace.describe(&[], (64, 64), None).is_empty());
    }
}
