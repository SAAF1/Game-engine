//! Takes the high tones from one voice. Kira's own filter needs a few milliseconds to reach a new setting, which lets
//! the sharp start of a sound through a wall unmuffled. This one can jump.

use crate::synth::LowPass;
use kira::{Frame, effect::Effect, info::Info};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Written by the simulation, read by the sound.
#[derive(Debug, Default)]
pub struct Cutoff {
    hz: AtomicU32,
    jump: AtomicBool,
}

impl Cutoff {
    /// Moves there while the next samples play.
    pub fn set(&self, hz: f64) {
        self.hz.store((hz as f32).to_bits(), Relaxed);
    }

    /// Is there at once, for a sound that starts now.
    pub fn start(&self, hz: f64) {
        self.set(hz);
        self.jump.store(true, Relaxed);
    }
}

pub struct Muffle {
    cutoff: Arc<Cutoff>,
    share: f64,
    ears: [LowPass; 2],
}

impl Muffle {
    pub fn new(cutoff: Arc<Cutoff>) -> Self {
        Self { cutoff, share: 1.0, ears: Default::default() }
    }
}

impl Effect for Muffle {
    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        let goal = LowPass::share(f64::from(f32::from_bits(self.cutoff.hz.load(Relaxed))), dt);
        if self.cutoff.jump.swap(false, Relaxed) {
            self.share = goal;
        }
        let change = (goal - self.share) / input.len() as f64;
        for frame in input {
            self.share += change;
            let [left, right] = &mut self.ears;
            frame.left = left.follow(frame.left.into(), self.share) as f32;
            frame.right = right.follow(frame.right.into(), self.share) as f32;
        }
        self.share = goal;
    }
}
