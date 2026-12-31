//! A stopwatch for the parts of a step, and a fingerprint of how everything is. Neither changes anything about a run.

use eng_ocean::{WaterBelow, WaterSample, WaterSurface};
use eng_physics::{BodyState, StepPart};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The parts of a step. Some come in two pieces, which count together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Events, orders and players, what drives, turns and weighs on things, and where balls should hit.
    Orders,
    /// What the sea does to everything that floats.
    Hulls,
    /// People who rest look around.
    Look,
    /// Everything solid moves and collides.
    Solid,
    /// People move.
    People,
    /// Loose water, in things and in the air.
    Loose,
    /// Where people face, and the lists for the picture.
    Frame,
    /// Who and what falls into the sea or stands in it.
    Splashes,
}

impl Part {
    pub const ALL: [Self; 8] = [
        Self::Orders,
        Self::Hulls,
        Self::Look,
        Self::Solid,
        Self::People,
        Self::Loose,
        Self::Frame,
        Self::Splashes,
    ];
}

impl From<StepPart> for Part {
    fn from(part: StepPart) -> Self {
        match part {
            StepPart::Look => Self::Look,
            StepPart::Solid => Self::Solid,
            StepPart::People => Self::People,
        }
    }
}

/// What one step cost, on this machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    /// In the order of [`Part::ALL`].
    pub took: [Duration; Part::ALL.len()],
    /// How many questions were put to the sea: how high it stands at a place, or how it moves below.
    pub asked: u64,
}

impl Parts {
    pub fn took(&self, part: Part) -> Duration {
        self.took[part as usize]
    }
}

pub(crate) struct Watch {
    /// When the last part was done.
    last: Instant,
    now: Parts,
    asked: Arc<AtomicU64>,
    before: Option<Parts>,
}

impl Watch {
    pub fn new(asked: Arc<AtomicU64>) -> Self {
        Self { last: Instant::now(), now: Parts::default(), asked, before: None }
    }

    pub fn last(&self) -> Option<&Parts> {
        self.before.as_ref()
    }

    pub fn begin(&mut self) {
        self.asked.store(0, Relaxed);
        (self.now, self.last) = (Parts::default(), Instant::now());
    }

    pub fn done(&mut self, part: Part) {
        let now = Instant::now();
        self.now.took[part as usize] += now - self.last;
        self.last = now;
    }

    pub fn end(&mut self) {
        self.now.asked = self.asked.load(Relaxed);
        self.before = Some(std::mem::take(&mut self.now));
    }
}

/// A sea that counts what it is asked.
pub(crate) struct Asked {
    pub sea: Box<dyn WaterSurface>,
    pub count: Arc<AtomicU64>,
}

impl WaterSurface for Asked {
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample {
        self.count.fetch_add(1, Relaxed);
        self.sea.sample(x, z, t)
    }

    fn below(&self, x: f64, z: f64, t: f64, from: f64, to: f64) -> WaterBelow {
        self.count.fetch_add(1, Relaxed);
        self.sea.below(x, z, t, from, to)
    }
}

/// Makes one number of many, the same for the same bits, as [`eng_ocean::pieces::Tank::check`] does.
pub(crate) struct Sum(pub u64);

impl Default for Sum {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Sum {
    pub fn whole(&mut self, number: u64) {
        for byte in number.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    pub fn numbers(&mut self, numbers: &[f64]) {
        numbers.iter().for_each(|number| self.whole(number.to_bits()));
    }

    pub fn body(&mut self, body: &BodyState) {
        self.numbers(&body.pose.position.to_array());
        self.numbers(&body.pose.rotation.to_array());
        self.numbers(&body.motion.linear.to_array());
        self.numbers(&body.motion.angular.to_array());
    }
}
