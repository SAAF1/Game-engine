//! Turns the whole mix down just before it would get too loud for the output, so it never clips.

use std::collections::VecDeque;

/// The loudest sample that ever comes out.
const CEILING: f64 = 0.95;
/// How far it looks ahead, samples: 4 ms at 48 kHz. The sound comes out that much later.
const AHEAD: usize = 192;
/// Seconds until it is most of the way back to full volume.
const RECOVER: f64 = 0.15;

/// Looks for the lowest gain within the next [`AHEAD`] samples and moves there in a straight line.
pub struct Limiter {
    waiting: VecDeque<[f64; 2]>,
    /// Gain each waiting sample needs, but recovering slowly.
    needed: f64,
    /// Candidates for the lowest gain, as (number of the sample, gain), lowest first.
    lowest: VecDeque<(u64, f64)>,
    /// The last [`AHEAD`] lowest gains, whose average is the gain.
    path: VecDeque<f64>,
    count: u64,
    /// Share of the way back to full volume in one sample.
    recover: f64,
}

impl Limiter {
    pub fn new(rate: u32) -> Self {
        Self {
            waiting: [[0.0; 2]; AHEAD].into(),
            needed: 1.0,
            lowest: VecDeque::new(),
            path: [1.0; AHEAD].into(),
            count: 0,
            recover: 1.0 - (-1.0 / (RECOVER * f64::from(rate))).exp(),
        }
    }

    pub fn next(&mut self, input: [f64; 2]) -> [f64; 2] {
        // A broken number must not silence the game for good.
        let input = if input.iter().all(|v| v.is_finite()) { input } else { [0.0; 2] };
        let peak = input[0].abs().max(input[1].abs());
        self.needed += (1.0 - self.needed) * self.recover;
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
        self.waiting.pop_front().unwrap_or_default().map(|v| v * gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::random;

    #[test]
    fn nothing_gets_past_the_ceiling_and_quiet_sound_is_left_alone() {
        let mut limiter = Limiter::new(48_000);
        for n in 0..200_000u64 {
            // Bursts of up to 20 times too loud, with silence between.
            let size = if n / 3000 % 3 == 0 { 20.0 * random(1, n / 3000).abs() } else { 0.0 };
            let out = limiter.next([size * random(2, n), size * random(3, n)]);
            assert!(out[0].abs().max(out[1].abs()) <= CEILING + 1e-9, "{out:?} at {n}");
        }
        let mut limiter = Limiter::new(48_000);
        let quiet: Vec<_> = (0..5000).map(|n| [0.9 * random(4, n); 2]).collect();
        let out: Vec<_> = quiet.iter().map(|f| limiter.next(*f)).collect();
        assert_eq!(limiter.next([f64::NAN, 1.0]).len(), 2);
        assert!((0..500).all(|_| limiter.next([0.5; 2])[0].is_finite()));
        assert!(out[AHEAD..].iter().zip(&quiet).all(|(a, b)| (a[0] - b[0]).abs() < 1e-9));
    }
}
