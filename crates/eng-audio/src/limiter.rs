//! Turns the whole mix down just before it would get too loud for the output, so it never clips.

use kira::{Frame, effect::Effect, info::Info};
use std::collections::VecDeque;

/// The loudest sample that ever comes out.
pub const CEILING: f64 = 0.95;
/// How far it looks ahead, samples: 4 ms at 48 kHz. The sound comes out that much later.
pub const AHEAD: usize = 192;
/// Seconds until it is most of the way back to full volume.
const RECOVER: f64 = 0.15;

/// Looks for the lowest gain within the next [`AHEAD`] samples and moves there in a straight line.
pub struct Limiter {
    waiting: VecDeque<Frame>,
    /// Gain each waiting sample needs, but recovering slowly.
    needed: f64,
    /// Candidates for the lowest gain, as (number of the sample, gain), lowest first.
    lowest: VecDeque<(u64, f64)>,
    /// The last [`AHEAD`] lowest gains, whose average is the gain.
    path: VecDeque<f64>,
    count: u64,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            waiting: [Frame::ZERO; AHEAD].into(),
            needed: 1.0,
            lowest: VecDeque::new(),
            path: [1.0; AHEAD].into(),
            count: 0,
        }
    }
}

impl Limiter {
    fn next(&mut self, input: Frame, recover: f64) -> Frame {
        let peak = f64::from(input.left.abs().max(input.right.abs()));
        self.needed += (1.0 - self.needed) * recover;
        if peak * self.needed > CEILING {
            self.needed = CEILING / peak;
        }
        while self.lowest.back().is_some_and(|(_, gain)| *gain >= self.needed) {
            self.lowest.pop_back();
        }
        self.lowest.push_back((self.count, self.needed));
        if self.lowest[0].0 + (AHEAD as u64) < self.count {
            self.lowest.pop_front();
        }
        self.count += 1;
        self.path.pop_front();
        self.path.push_back(self.lowest[0].1);
        self.waiting.push_back(input);
        let gain = self.path.iter().sum::<f64>() / AHEAD as f64;
        self.waiting.pop_front().unwrap_or(Frame::ZERO) * gain as f32
    }
}

impl Effect for Limiter {
    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        let recover = 1.0 - (-dt / RECOVER).exp();
        for frame in input {
            // A broken number must not silence the game for good.
            let sound = if frame.left.is_finite() && frame.right.is_finite() { *frame } else { Frame::ZERO };
            *frame = self.next(sound, recover);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::random;

    #[test]
    fn nothing_gets_past_the_ceiling_and_quiet_sound_is_left_alone() {
        let mut limiter = Limiter::default();
        let recover = 1.0 - (-1.0 / 48_000.0 / RECOVER).exp();
        for n in 0..200_000u64 {
            // Bursts of up to 20 times too loud, with silence between.
            let size = if n / 3000 % 3 == 0 { 20.0 * random(1, n / 3000).abs() } else { 0.0 };
            let out = limiter.next(Frame::new((size * random(2, n)) as f32, (size * random(3, n)) as f32), recover);
            assert!(f64::from(out.left.abs().max(out.right.abs())) <= CEILING + 1e-6, "{out:?} at {n}");
        }
        let mut limiter = Limiter::default();
        let quiet: Vec<_> = (0..5000).map(|n| Frame::from_mono((0.9 * random(4, n)) as f32)).collect();
        let out: Vec<_> = quiet.iter().map(|f| limiter.next(*f, recover)).collect();
        assert!(out[AHEAD..].iter().zip(&quiet).all(|(a, b)| (a.left - b.left).abs() < 1e-6));
    }
}
