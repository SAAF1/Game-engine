//! Whether the graphics card still does what it is asked to. A Mac shuts a program out after two hangs in a row. The
//! program goes on without noticing, and pictures that are never drawn look fast.

use bevy::render::renderer::RenderQueue;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

/// Seconds. Slower than any picture, quicker than a Mac restarts its card.
const LATE: f32 = 0.25;
/// Seconds. Long enough for shaders that are still being made.
const NEVER: f32 = 10.0;

/// Seconds.
const LONGEST: f32 = 1.0;

#[derive(Default)]
pub(super) struct Answers {
    asked: u32,
    answered: Arc<AtomicU32>,
    seen: u32,
    /// Since the last answer.
    waited: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    Fine,
    /// It answered after so many seconds.
    Late(f32),
    Never,
}

impl Answers {
    /// Asks for a sign once a picture, `frame` seconds after the last one.
    pub fn look(&mut self, queue: &RenderQueue, frame: f32) -> Answer {
        let found = self.judge(self.answered.load(Ordering::Relaxed), frame);
        self.asked += 1;
        let (answered, sign) = (self.answered.clone(), self.asked);
        queue.on_submitted_work_done(move || _ = answered.fetch_max(sign, Ordering::Relaxed));
        found
    }

    fn judge(&mut self, answered: u32, frame: f32) -> Answer {
        // One long picture, while shaders are made, says nothing about the card.
        self.waited += frame.min(LONGEST);
        if answered != self.seen || self.asked == 0 {
            self.seen = answered;
            let waited = std::mem::take(&mut self.waited);
            return if waited > LATE && self.asked > 0 { Answer::Late(waited) } else { Answer::Fine };
        }
        if self.waited > NEVER { Answer::Never } else { Answer::Fine }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_stops_is_noticed() {
        let mut answers = Answers { asked: 1, ..Default::default() };
        assert_eq!(answers.judge(1, 0.02), Answer::Fine);
        assert_eq!(answers.judge(1, 0.3), Answer::Fine);
        assert_eq!(answers.judge(2, 0.1), Answer::Late(0.4));
        let after = (0..20).map(|_| answers.judge(2, NEVER)).position(|answer| answer == Answer::Never);
        assert_eq!(after, Some(10));
    }
}
