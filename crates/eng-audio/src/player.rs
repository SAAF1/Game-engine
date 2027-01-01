use crate::bank::{Bank, HIGHEST_HZ};
use crate::mixer::{Desk, Mixer, Order, Reach, Sample, connect};
use crate::synth::{mix, random, samples};
use crate::weather::Mood;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

/// Sounds softer than this aren't started, dB.
const SILENCE: f64 = -72.0;
/// How far a sound beside the listener moves to one ear. All the way would be like a headphone with one side broken.
const SIDE: f64 = 0.8;
/// Air takes high tones away: from this distance on, metres, the highest tones fade.
const HAZE: f64 = 40.0;
/// Share of the way to a new muffling that a sound goes in one step.
const WALLS_FOLLOW: f64 = 0.15;
/// In air of 20 degrees, metres per second.
const SPEED_OF_SOUND: f64 = 343.0;
/// How far a sound gets in one step, metres. Whoever moves further in one step has jumped, as at a camera's cut.
const STRIDE: f64 = SPEED_OF_SOUND * DT;
/// Nobody notices the delay of what is nearer than this, metres.
const AT_ONCE: f64 = 2.0;
/// The most sounds on their way to the listener.
const ON_THE_WAY: usize = 256;
/// From 10 times the bank's reference impulse on, a hit gets this much louder for each further 10 times, dB. Below, it
/// is 20.
const HARDER: f64 = 5.0;
/// Up to this many times the reference impulse, as a power of 10.
const HARDEST: f64 = 3.0;
/// The mass of a thing changes the speed of its sound no further than this.
const DEEPEST: f64 = 0.25;
const HIGHEST: f64 = 1.5;

/// Plays the sounds of one listener.
pub struct Player {
    bank: Bank,
    samples: BTreeMap<String, Vec<Sample>>,
    desk: Desk,
    voices: Vec<Option<Playing>>,
    /// The first that happened comes first.
    coming: Vec<Coming>,
    /// Where the listener was in the last step.
    last: Option<DVec3>,
    /// Of the last sound started.
    serial: u64,
    dropped: u64,
    output: Output,
}

enum Output {
    File {
        mixer: Box<Mixer>,
        frames: Vec<[f64; 2]>,
        recording: Vec<f32>,
    },
    #[cfg(feature = "speakers")]
    Speakers(speakers::Speakers),
}

/// What sounds, and where. It stays where it began, but the listener can move and turn.
struct Source {
    position: DVec3,
    /// Level at 1 m.
    level_db: f64,
    size: f64,
    priority_db: f64,
    bodies: Vec<BodyId>,
    sample: Sample,
    speed: f64,
}

/// A sound that hasn't reached the listener yet.
struct Coming {
    source: Source,
    /// Steps since it happened.
    steps: u64,
    /// Asked only when it matters, because it takes rays.
    blocked: Option<f64>,
}

impl Coming {
    /// How far it has got.
    fn way(&self) -> f64 {
        self.steps as f64 * STRIDE
    }

    /// Whether it has got to someone so far away. A millionth of a metre is for rounding.
    fn reaches(&self, distance: f64) -> bool {
        distance < AT_ONCE || distance <= self.way() + 1e-6
    }

    fn blocked(&mut self, listener: &Listener, space: &impl Space) -> f64 {
        let Source { position, bodies, .. } = &self.source;
        *self.blocked.get_or_insert_with(|| share(space.blocked(listener.position, *position, bodies)))
    }
}

/// A sound that is heard now.
struct Playing {
    serial: u64,
    source: Source,
    blocked: f64,
    /// Simulation steps of the sample that have played.
    age: f64,
    /// The loudest it can still get at the ear, with its priority. Decides who gives way.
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
        Self::new(bank, |voices| speakers::open(voices).map(|(desk, speakers)| (desk, Output::Speakers(speakers))))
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
        Ok(Self { bank, samples, desk, voices, coming: Vec::new(), last: None, serial: 0, dropped: 0, output })
    }

    /// Sounds playing now.
    pub fn playing(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    /// Sounds that have happened but haven't reached the listener yet.
    pub fn on_the_way(&self) -> usize {
        self.coming.len()
    }

    /// Events so far that made no sound because every voice was busy with something louder, or because too many louder
    /// ones were on their way.
    pub fn dropped(&self) -> u64 {
        self.dropped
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

    /// Call once per simulation step: starts the sounds that reach the listener and moves the others around them. Those of
    /// `events` start now if they are near, and later if they are far.
    ///
    /// Refuses a listener or an event that makes no sense, and then does nothing at all in this step.
    pub fn step(
        &mut self,
        listener: &Listener,
        events: &[Event],
        weather: &Weather,
        space: &impl Space,
    ) -> Result<(), AudioError> {
        // One value that isn't a number would stay in the filters and silence the sounds that are playing.
        let Listener { position, rotation } = *listener;
        if !position.is_finite() || !rotation.is_finite() || (rotation.length() - 1.0).abs() > 1e-3 {
            return Err(AudioError::Invalid(format!("nobody can listen at {position}, turned by {rotation}")));
        }
        for event in events {
            self.resolve(event)?;
        }
        #[cfg(feature = "speakers")]
        if let Output::Speakers(speakers) = &mut self.output {
            speakers.check()?;
        }
        let covered = share(space.covered(listener.position));
        self.order(Order::Weather(Mood::of(weather, covered, &self.bank)))?;
        for voice in 0..self.voices.len() {
            let Some(playing) = &mut self.voices[voice] else { continue };
            if self.desk.finished(voice) == playing.serial {
                self.voices[voice] = None;
                continue;
            }
            // Walls come and go in steps while people walk. The ear shouldn't notice them.
            let source = &playing.source;
            let blocked = share(space.blocked(listener.position, source.position, &source.bodies));
            playing.blocked += (blocked - playing.blocked) * WALLS_FOLLOW;
            let heard = heard(listener, source, playing.blocked, &self.bank);
            playing.age += source.speed;
            playing.weight = heard.level_db + source.sample.left_db(playing.age) + source.priority_db;
            self.order(Order::Move { voice, reach: heard.reach() })?;
        }
        self.arrive(listener, events, space)?;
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

    /// Name of the sound an event makes, and how much louder than usual it is, dB. `None` if it is too weak to hear.
    fn resolve<'a>(&'a self, event: &'a Event) -> Result<Option<(&'a str, f64)>, AudioError> {
        let refuse = |message: String| Err(AudioError::Invalid(format!("event {}: {message}", event.id)));
        if !event.position.is_finite() {
            return refuse(format!("it happened nowhere, at {}", event.position));
        }
        if let Some(mass) = event.mass.filter(|mass| !(mass.is_finite() && *mass > 0.0)) {
            return refuse(format!("nothing has a mass of {mass} kg"));
        }
        let (name, strength) = match &event.kind {
            Kind::Impact { materials: [a, b], impulse } => {
                (self.bank.impact(a, b), impulse / self.bank.impact_reference)
            }
            Kind::Named { sound, strength } => (sound.as_str(), *strength),
        };
        if !strength.is_finite() {
            return refuse(format!("a strength of {strength} can't be played"));
        }
        if !self.bank.sounds.contains_key(name) {
            return refuse(format!("there is no sound called `{name}`"));
        }
        let power = strength.log10();
        let (least, harder) = match &event.kind {
            Kind::Impact { .. } => {
                let least = self.bank.impact_least / self.bank.impact_reference;
                (least, HARDER * (power.min(HARDEST) - 1.0).max(0.0))
            }
            Kind::Named { .. } => (0.0, 0.0),
        };
        Ok((strength > 0.0 && strength >= least).then(|| (name, 20.0 * power.min(1.0) + harder)))
    }

    /// What an event sounds like, wherever it is heard. `None` if it is too weak to hear.
    fn source(&self, event: &Event) -> Result<Option<Source>, AudioError> {
        let Some((name, louder_db)) = self.resolve(event)? else { return Ok(None) };
        let sound = &self.bank.sounds[name];
        // The variation comes from the event itself, so nothing has to be remembered between steps.
        let vary = |n: u64| random(mix(event.id), n);
        let variants = &self.samples[name];
        // The larger a thing, the lower it rings.
        let ratio = event.mass.map_or(1.0, |mass| mass / self.bank.pitch_mass_kg);
        let higher = ratio.powf(-self.bank.pitch_falls).clamp(DEEPEST, HIGHEST);
        Ok(Some(Source {
            position: event.position,
            level_db: sound.loudness_db + louder_db + sound.loudness_spread_db * vary(0),
            size: sound.size_m,
            priority_db: sound.priority_db,
            bodies: event.bodies.clone(),
            sample: variants[(mix(event.id ^ 0x5bd1_e995) % variants.len() as u64) as usize].clone(),
            speed: (1.0 + sound.pitch_spread * vary(1)) * higher,
        }))
    }

    /// Lets every sound on its way get one step further, adds those of `events`, and starts those that are here.
    fn arrive(&mut self, listener: &Listener, events: &[Event], space: &impl Space) -> Result<(), AudioError> {
        let ear = listener.position;
        let jumped = self.last.replace(ear).is_some_and(|last| last.distance(ear) > STRIDE);
        let mut coming = std::mem::take(&mut self.coming);
        coming.iter_mut().for_each(|sound| sound.steps += 1);
        if jumped {
            // The others passed the new place before the listener got there.
            coming.retain(|sound| sound.source.position.distance(ear) > sound.way() - STRIDE);
        }
        for event in events {
            coming.extend(self.source(event)?.map(|source| Coming { source, steps: 0, blocked: None }));
        }
        for mut sound in coming {
            if sound.reaches(sound.source.position.distance(ear)) {
                // The listener and the walls may have moved since it was last asked.
                sound.blocked = None;
                let blocked = sound.blocked(listener, space);
                self.start(listener, sound.source, blocked)?;
            } else {
                // Nobody will hear it nearer than it has got, less the step they move towards it meanwhile.
                let nearest = (sound.way() - STRIDE).max(sound.source.size);
                if sound.source.level_db - 20.0 * nearest.log10() >= SILENCE {
                    self.coming.push(sound);
                }
            }
        }
        self.thin_out(listener, space);
        Ok(())
    }

    /// Forgets the quietest of too many sounds on their way.
    fn thin_out(&mut self, listener: &Listener, space: &impl Space) {
        let over = self.coming.len().saturating_sub(ON_THE_WAY);
        if over == 0 {
            return;
        }
        let mut order = Vec::with_capacity(self.coming.len());
        for (place, sound) in self.coming.iter_mut().enumerate() {
            let blocked = sound.blocked(listener, space);
            let level_db = heard(listener, &sound.source, blocked, &self.bank).level_db;
            order.push((level_db + sound.source.priority_db, level_db >= SILENCE, place));
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        order.truncate(over);
        self.dropped += order.iter().filter(|(_, audible, _)| *audible).count() as u64;
        let leaves: BTreeSet<usize> = order.into_iter().map(|(_, _, place)| place).collect();
        let mut places = 0..;
        self.coming.retain(|_| places.next().is_none_or(|place| !leaves.contains(&place)));
    }

    fn start(&mut self, listener: &Listener, source: Source, blocked: f64) -> Result<(), AudioError> {
        let heard = heard(listener, &source, blocked, &self.bank);
        let weight = heard.level_db + source.priority_db;
        if heard.level_db < SILENCE {
            return Ok(());
        }
        // A free voice, or the least important one if this matters more.
        let order = |v: &Option<Playing>| v.as_ref().map_or(f64::MIN, |p| p.weight);
        let quietest = (0..self.voices.len())
            .min_by(|a, b| order(&self.voices[*a]).total_cmp(&order(&self.voices[*b])))
            .filter(|voice| order(&self.voices[*voice]) < weight);
        let Some(voice) = quietest else {
            self.dropped += 1;
            return Ok(());
        };
        self.serial += 1;
        let (serial, sample, speed) = (self.serial, source.sample.clone(), source.speed);
        self.order(Order::Start { voice, serial, sample, speed, reach: heard.reach() })?;
        // Taken over before it made any sound.
        self.dropped += u64::from(self.voices[voice].as_ref().is_some_and(|old| old.age == 0.0));
        self.voices[voice] = Some(Playing { serial, source, blocked, age: 0.0, weight });
        Ok(())
    }
}

/// What a [`Space`] says, made safe: a share from 0 to 1. Not a number counts as nothing in the way.
fn share(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) }
}

/// Half as loud, 6 dB less, at twice the distance, as in the open. To the right of the listener is their own +X.
fn heard(listener: &Listener, source: &Source, blocked: f64, bank: &Bank) -> Heard {
    let line = listener.rotation.inverse() * (source.position - listener.position);
    let distance = line.length();
    if !distance.is_finite() {
        return Heard { level_db: f64::NEG_INFINITY, pan: 0.0, cutoff_hz: bank.walls.cutoff_hz };
    }
    let far = distance.max(source.size);
    // Something as near as its own size is all around.
    let pan = SIDE * line.x / far;
    let clear = HIGHEST_HZ / (1.0 + distance / HAZE);
    Heard {
        level_db: source.level_db - 20.0 * far.log10() - bank.walls.quieter_db * blocked,
        pan,
        cutoff_hz: clear * (bank.walls.cutoff_hz.min(clear) / clear).powf(blocked),
    }
}
