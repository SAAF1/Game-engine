//! Adds everything up. Runs beside the simulation, on the sound card's own thread, so it never waits for anything:
//! orders come through a channel, and it only tells back which voices are finished.

use crate::flow::{Course, PLACES, Stream};
use crate::limiter::Limiter;
use crate::synth::LowPass;
use crate::weather::{Endless, Mood};
use eng_core::DT;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};

/// How fast a sound that has to give way fades, seconds.
const GIVE_WAY: f64 = 0.005;

#[derive(Clone, Debug)]
pub struct Sample {
    pub rate: u32,
    pub values: Arc<[f32]>,
    /// The loudest that is still to come, for each simulation step after the start. 1 at first.
    pub ahead: Arc<[f32]>,
}

impl Sample {
    pub fn new(rate: u32, values: Vec<f32>) -> Self {
        let step = ((f64::from(rate) * DT).round() as usize).max(1);
        let mut ahead: Vec<f32> =
            values.chunks(step).map(|part| part.iter().fold(0.0, |peak: f32, v| peak.max(v.abs()))).collect();
        for i in (1..ahead.len()).rev() {
            ahead[i - 1] = ahead[i - 1].max(ahead[i]);
        }
        Self { rate, values: values.into(), ahead: ahead.into() }
    }

    /// How loud what is left can still get, dB, after playing for `steps` simulation steps.
    pub fn left_db(&self, steps: f64) -> f64 {
        let peak = self.ahead.get(steps as usize).copied().unwrap_or(0.0);
        20.0 * f64::from(peak).max(1e-10).log10()
    }
}

/// How a voice should reach the two ears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    pub ears: [f64; 2],
    pub cutoff_hz: f64,
}

pub enum Order {
    /// `serial` is never used twice. What the voice played before fades out.
    Start {
        voice: usize,
        serial: u64,
        sample: Sample,
        speed: f64,
        reach: Reach,
    },
    /// Moves there during the next step.
    Move {
        voice: usize,
        reach: Reach,
    },
    Weather(Mood),
    Flow {
        place: usize,
        course: Course,
    },
}

/// The simulation's end.
pub struct Desk {
    orders: Sender<Order>,
    /// Serial of the last sound each voice has finished.
    finished: Arc<[AtomicU64]>,
}

impl Desk {
    /// `false` if the mixer is gone.
    pub fn send(&self, order: Order) -> bool {
        self.orders.send(order).is_ok()
    }

    pub fn finished(&self, voice: usize) -> u64 {
        self.finished[voice].load(Relaxed)
    }
}

/// The sound card's end.
pub struct Mixer {
    orders: Receiver<Order>,
    finished: Arc<[AtomicU64]>,
    voices: Vec<Voice>,
    weather: Endless,
    flows: [Stream; PLACES],
    limiter: Limiter,
    /// Seconds per sample.
    dt: f64,
}

#[derive(Default)]
struct Voice {
    now: Option<Strand>,
    leaving: Option<Strand>,
}

/// One sound being played.
struct Strand {
    serial: u64,
    sample: Sample,
    /// In samples of its own rate.
    at: f64,
    speed: f64,
    ears: [f64; 2],
    share: f64,
    goal: Reach,
    /// Samples until it is at its goal.
    left: f64,
    muffle: LowPass,
}

impl Strand {
    /// Smooth curve through the four values around the place (Catmull-Rom). `None` after the end.
    fn value(&self) -> Option<f64> {
        let i = self.at as usize;
        let values = &self.sample.values;
        if i >= values.len() {
            return None;
        }
        let get = |i: Option<usize>| i.and_then(|i| values.get(i)).map_or(0.0, |v| f64::from(*v));
        let [a, b, c, d] = [i.checked_sub(1), Some(i), Some(i + 1), Some(i + 2)].map(get);
        let t = self.at - i as f64;
        Some(b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a))))
    }

    /// Adds itself to `out` and returns whether there is more to come.
    fn add(&mut self, out: &mut [[f64; 2]], dt: f64) -> bool {
        let goal = LowPass::share(self.goal.cutoff_hz, dt);
        for frame in out {
            let Some(value) = self.value() else { return false };
            if self.left >= 1.0 {
                for (ear, goal) in self.ears.iter_mut().zip(self.goal.ears) {
                    *ear += (goal - *ear) / self.left;
                }
                self.share += (goal - self.share) / self.left;
                self.left -= 1.0;
            } else {
                (self.ears, self.share) = (self.goal.ears, goal);
            }
            let value = self.muffle.follow(value, self.share);
            frame[0] += value * self.ears[0];
            frame[1] += value * self.ears[1];
            self.at += self.speed;
        }
        true
    }
}

/// Both ends, for sound with `rate` samples per second.
pub fn connect(voices: usize, rate: u32) -> (Desk, Mixer) {
    let (sender, receiver) = channel();
    let finished: Arc<[AtomicU64]> = (0..voices).map(|_| AtomicU64::new(0)).collect();
    let mixer = Mixer {
        orders: receiver,
        finished: finished.clone(),
        voices: (0..voices).map(|_| Voice::default()).collect(),
        weather: Endless::default(),
        flows: Default::default(),
        limiter: Limiter::new(rate),
        dt: 1.0 / f64::from(rate),
    };
    (Desk { orders: sender, finished }, mixer)
}

impl Mixer {
    /// Fills `out` with the next left and right values.
    pub fn mix(&mut self, out: &mut [[f64; 2]]) {
        while let Ok(order) = self.orders.try_recv() {
            self.obey(order);
        }
        out.fill([0.0; 2]);
        for (voice, finished) in self.voices.iter_mut().zip(self.finished.iter()) {
            if let Some(strand) = &mut voice.now
                && !strand.add(out, self.dt)
            {
                finished.store(strand.serial, Relaxed);
                voice.now = None;
            }
            if let Some(strand) = &mut voice.leaving
                && (!strand.add(out, self.dt) || strand.ears == [0.0; 2])
            {
                voice.leaving = None;
            }
        }
        self.weather.add(out, self.dt);
        for flow in &mut self.flows {
            flow.add(out, self.dt);
        }
        for frame in out {
            *frame = self.limiter.next(*frame);
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Start { voice, serial, sample, speed, reach } => {
                let voice = &mut self.voices[voice];
                // One that hasn't made a sound yet can go at once, and mustn't cut off the one before it.
                if let Some(mut old) = voice.now.take().filter(|old| old.at > 0.0) {
                    old.goal.ears = [0.0; 2];
                    old.left = GIVE_WAY / self.dt;
                    voice.leaving = Some(old);
                }
                let speed = speed * f64::from(sample.rate) * self.dt;
                voice.now = Some(Strand {
                    serial,
                    sample,
                    at: 0.0,
                    speed,
                    ears: reach.ears,
                    // Muffled from the first value on, or the sharp start of a sound would come through walls.
                    share: LowPass::share(reach.cutoff_hz, self.dt),
                    goal: reach,
                    left: 0.0,
                    muffle: LowPass::default(),
                });
            }
            Order::Move { voice, reach } => {
                if let Some(strand) = &mut self.voices[voice].now {
                    strand.goal = reach;
                    strand.left = DT / self.dt;
                }
            }
            Order::Weather(mood) => self.weather.goal = mood,
            Order::Flow { place, course } => self.flows[place].goal = course,
        }
    }
}
