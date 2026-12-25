use crate::bank::{Bank, HIGHEST_HZ, Sound};
use crate::mixer::{Desk, Mixer, Order, Reach, Sample, connect};
use crate::synth::{mix, random, samples};
use crate::weather::Mood;
use crate::*;
use std::collections::BTreeMap;

/// Sounds softer than this aren't started, dB.
const SILENCE: f64 = -72.0;
/// How far a sound beside the listener moves to one ear. All the way would be like a headphone with one side broken.
const SIDE: f64 = 0.8;
/// Air takes high tones away: from this distance on, metres, the highest tones fade.
const HAZE: f64 = 40.0;
/// Share of the way to a new muffling that a sound goes in one step.
const WALLS_FOLLOW: f64 = 0.15;

/// Plays the sounds of one listener.
pub struct Player {
    bank: Bank,
    samples: BTreeMap<String, Vec<Sample>>,
    desk: Desk,
    voices: Vec<Option<Playing>>,
    /// Of the last sound started.
    serial: u64,
    output: Output,
}

enum Output {
    File {
        mixer: Box<Mixer>,
        frames: Vec<[f64; 2]>,
        recording: Vec<f32>,
    },
    #[cfg(feature = "speakers")]
    Speakers(#[expect(dead_code, reason = "sound stops when it is dropped")] cpal::Stream),
}

/// A sound on its way. It stays where it began, but the listener can move and turn.
struct Playing {
    serial: u64,
    position: DVec3,
    /// Level at 1 m.
    level_db: f64,
    size: f64,
    priority_db: f64,
    bodies: Vec<BodyId>,
    blocked: f64,
    /// Loudness at the ear in the last step, with its priority. Decides who gives way.
    weight: f64,
}

/// What reaches the listener of a sound.
#[derive(Clone, Copy, Debug)]
struct Heard {
    level_db: f64,
    /// -1 is all left, 1 all right.
    pan: f64,
    cutoff_hz: f64,
}

impl Heard {
    /// Shares the power between the ears, so that a sound passing by keeps its strength.
    fn reach(&self) -> Reach {
        let level = 10f64.powf(self.level_db / 20.0);
        Reach { ears: [1.0 - self.pan, 1.0 + self.pan].map(|share| level * share.sqrt()), cutoff_hz: self.cutoff_hz }
    }
}

impl Player {
    /// Without a sound card. Every [`Player::step`] adds 800 values per ear to [`Player::recording`]. The result
    /// never depends on how fast the computer is.
    pub fn record(bank: Bank) -> Result<Self, AudioError> {
        Self::new(bank, |voices| {
            let (desk, mixer) = connect(voices, RATE);
            let frames = vec![[0.0; 2]; (f64::from(RATE) * DT).round() as usize];
            Ok((desk, Output::File { mixer: Box::new(mixer), frames, recording: Vec::new() }))
        })
    }

    /// Through the sound card the system prefers.
    #[cfg(feature = "speakers")]
    pub fn speakers(bank: Bank) -> Result<Self, AudioError> {
        Self::new(bank, |voices| speakers::open(voices).map(|(desk, stream)| (desk, Output::Speakers(stream))))
    }

    fn new(bank: Bank, open: impl FnOnce(usize) -> Result<(Desk, Output), AudioError>) -> Result<Self, AudioError> {
        bank.validate()?;
        let samples = bank
            .sounds
            .iter()
            .map(|(name, sound)| Ok((name.clone(), samples(name, &sound.samples)?)))
            .collect::<Result<_, AudioError>>()?;
        let (desk, output) = open(bank.voices)?;
        let voices = (0..bank.voices).map(|_| None).collect();
        Ok(Self { bank, samples, desk, voices, serial: 0, output })
    }

    /// Sounds playing now.
    pub fn playing(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    /// Left, right, left, right..., [`RATE`] of each per second. Empty when playing through speakers.
    pub fn recording(&self) -> &[f32] {
        match &self.output {
            Output::File { recording, .. } => recording,
            #[cfg(feature = "speakers")]
            Output::Speakers(_) => &[],
        }
    }

    fn order(&self, order: Order) -> Result<(), AudioError> {
        if self.desk.send(order) { Ok(()) } else { Err(AudioError::Output("the sound card has gone".into())) }
    }

    /// Call once per simulation step: starts the sounds of `events` and moves the others around the listener.
    pub fn step(
        &mut self,
        listener: &Listener,
        events: &[Event],
        weather: &Weather,
        space: &impl Space,
    ) -> Result<(), AudioError> {
        self.order(Order::Weather(Mood::of(weather, space.covered(listener.position), &self.bank)))?;
        for voice in 0..self.voices.len() {
            let Some(playing) = &mut self.voices[voice] else { continue };
            if self.desk.finished(voice) == playing.serial {
                self.voices[voice] = None;
                continue;
            }
            // Walls come and go in steps while people walk. The ear shouldn't notice them.
            let blocked = space.blocked(listener.position, playing.position, &playing.bodies);
            playing.blocked += (blocked - playing.blocked) * WALLS_FOLLOW;
            let heard = heard(listener, playing.position, playing.level_db, playing.size, playing.blocked, &self.bank);
            playing.weight = heard.level_db + playing.priority_db;
            self.order(Order::Move { voice, reach: heard.reach() })?;
        }
        for event in events {
            self.start(listener, event, space)?;
        }
        match &mut self.output {
            Output::File { mixer, frames, recording } => {
                mixer.mix(frames);
                recording.extend(frames.iter().flatten().map(|v| *v as f32));
            }
            #[cfg(feature = "speakers")]
            Output::Speakers(_) => {}
        }
        Ok(())
    }

    fn start(&mut self, listener: &Listener, event: &Event, space: &impl Space) -> Result<(), AudioError> {
        if !event.position.is_finite() {
            return Err(AudioError::Invalid(format!("event {} happened nowhere: {}", event.id, event.position)));
        }
        let (name, strength) = match &event.kind {
            Kind::Impact { impulse, .. } if *impulse < self.bank.impact_least => return Ok(()),
            Kind::Impact { materials: [a, b], impulse } => {
                (self.bank.impact(a, b), impulse / self.bank.impact_reference)
            }
            Kind::Named { sound, strength } => (sound.as_str(), *strength),
        };
        let Some(sound) = self.bank.sounds.get(name) else {
            return Err(AudioError::Invalid(format!("event {}: there is no sound called `{name}`", event.id)));
        };
        if !(strength > 0.0 && strength.is_finite()) {
            return Ok(());
        }
        // The variation comes from the event itself, so nothing has to be remembered between steps.
        let vary = |n: u64| random(mix(event.id), n);
        let level_db = sound.loudness_db + 20.0 * strength.log10().min(1.0) + sound.loudness_spread_db * vary(0);
        let Sound { size_m: size, priority_db, .. } = *sound;
        let blocked = space.blocked(listener.position, event.position, &event.bodies);
        let heard = heard(listener, event.position, level_db, size, blocked, &self.bank);
        let weight = heard.level_db + priority_db;
        if heard.level_db < SILENCE {
            return Ok(());
        }
        // A free voice, or the least important one if this matters more.
        let order = |v: &Option<Playing>| v.as_ref().map_or(f64::MIN, |p| p.weight);
        let quietest = (0..self.voices.len())
            .min_by(|a, b| order(&self.voices[*a]).total_cmp(&order(&self.voices[*b])))
            .filter(|voice| order(&self.voices[*voice]) < weight);
        let Some(voice) = quietest else { return Ok(()) };
        let variants = &self.samples[name];
        let sample = variants[(mix(event.id ^ 0x5bd1_e995) % variants.len() as u64) as usize].clone();
        let speed = 1.0 + sound.pitch_spread * vary(1);
        self.serial += 1;
        let serial = self.serial;
        self.order(Order::Start { voice, serial, sample, speed, reach: heard.reach() })?;
        self.voices[voice] = Some(Playing {
            serial,
            position: event.position,
            level_db,
            size,
            priority_db,
            bodies: event.bodies.clone(),
            blocked,
            weight,
        });
        Ok(())
    }
}

/// Half as loud, 6 dB less, at twice the distance, as in the open. To the right of the listener is their own +X.
fn heard(listener: &Listener, source: DVec3, level_db: f64, size: f64, blocked: f64, bank: &Bank) -> Heard {
    let line = listener.rotation.inverse() * (source - listener.position);
    let distance = line.length();
    let far = distance.max(size);
    // Something as near as its own size is all around.
    let pan = SIDE * line.x / far;
    let clear = HIGHEST_HZ / (1.0 + distance / HAZE);
    Heard {
        level_db: level_db - 20.0 * far.log10() - bank.walls.quieter_db * blocked,
        pan,
        cutoff_hz: clear * (bank.walls.cutoff_hz.min(clear) / clear).powf(blocked),
    }
}
