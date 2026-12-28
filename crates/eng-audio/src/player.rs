use crate::bank::{Bank, HIGHEST_HZ, Sound};
use crate::flow::{Course, FADED, FLOWS, PLACES};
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
    /// What goes on, until it is told otherwise.
    flows: Vec<Flow>,
    streams: [Option<Streaming>; PLACES],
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
    sample: Sample,
    speed: f64,
    /// Simulation steps of the sample that have played.
    age: f64,
    /// The loudest it can still get at the ear, with its priority. Decides who gives way.
    weight: f64,
}

/// A flow that has a place in the mixer.
#[derive(Clone, Copy, Debug)]
struct Streaming {
    id: u64,
    course: Course,
    blocked: f64,
    /// Steps since it ended.
    over: u32,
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
        let (flows, streams) = (Vec::new(), [None; PLACES]);
        Ok(Self { bank, samples, desk, voices, flows, streams, serial: 0, dropped: 0, output })
    }

    /// Sounds playing now.
    pub fn playing(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    /// Events so far that made no sound because every voice was busy with something louder.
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

    /// What goes on sounding from the next step on, instead of everything given before. The loudest 16 are heard.
    ///
    /// Refuses all of them if one makes no sense, and then the old ones go on.
    pub fn flows(&mut self, flows: Vec<Flow>) -> Result<(), AudioError> {
        for (i, flow) in flows.iter().enumerate() {
            let refuse = |message: &str| Err(AudioError::Invalid(format!("flow {}: {message}", flow.id)));
            if !flow.position.is_finite() || !flow.speed.is_finite() {
                return refuse("its place or speed isn't a number");
            }
            if !self.bank.flows.contains_key(&flow.sound) {
                return refuse(&format!("there is no flow called `{}`", flow.sound));
            }
            if flows[..i].iter().any(|other| other.id == flow.id) {
                return refuse("there are two with this id");
            }
        }
        self.flows = flows;
        Ok(())
    }

    fn stream(&mut self, listener: &Listener, space: &impl Space) -> Result<(), AudioError> {
        let level = |flow: &Flow| {
            let sound = &self.bank.flows[&flow.sound];
            let louder = 20.0 * sound.level_power * (flow.speed.abs() / sound.at_mps).max(1e-9).log10();
            sound.loudness_db + louder.min(sound.most_db)
        };
        let clear = |flow: &Flow| {
            let size = self.bank.flows[&flow.sound].size_m;
            heard(listener, flow.position, level(flow), size, 0.0, &self.bank).level_db
        };
        let mut wanted: Vec<(f64, &Flow)> = self.flows.iter().map(|flow| (clear(flow), flow)).collect();
        wanted.retain(|(level_db, _)| *level_db >= SILENCE);
        wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        wanted.truncate(FLOWS);
        for place in &mut self.streams {
            let Some(old) = place else { continue };
            if wanted.iter().all(|(_, flow)| flow.id != old.id) {
                old.over += 1;
                old.course.reach.ears = [0.0; 2];
            }
        }
        let free = |place: &Option<Streaming>| place.is_none();
        for (_, flow) in wanted {
            let place = self.streams.iter().position(|s| s.is_some_and(|s| s.id == flow.id));
            // If all have to change again and again, those that have faded the longest go first.
            let place = place.or_else(|| self.streams.iter().position(free));
            let oldest = || (0..PLACES).max_by_key(|i| self.streams[*i].map_or(0, |s| s.over)).unwrap_or(0);
            let place = place.unwrap_or_else(oldest);
            let blocked = share(space.blocked(listener.position, flow.position, &flow.bodies));
            let known = self.streams[place].filter(|old| old.id == flow.id);
            let blocked = known.map_or(blocked, |old| old.blocked + (blocked - old.blocked) * WALLS_FOLLOW);
            let serial = known.map_or_else(
                || {
                    self.serial += 1;
                    self.serial
                },
                |old| old.course.serial,
            );
            let sound = &self.bank.flows[&flow.sound];
            let reach = heard(listener, flow.position, level(flow), sound.size_m, blocked, &self.bank).reach();
            let course = Course { serial, reach, ..Course::of(sound, flow.speed.abs()) };
            self.streams[place] = Some(Streaming { id: flow.id, course, blocked, over: 0 });
        }
        for (place, stream) in self.streams.iter().enumerate() {
            if let Some(Streaming { course, .. }) = stream {
                self.order(Order::Flow { place, course: *course })?;
            }
        }
        for stream in &mut self.streams {
            *stream = stream.filter(|stream| stream.over <= FADED);
        }
        Ok(())
    }

    /// Call once per simulation step: starts the sounds of `events` and moves the others around the listener.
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
        self.stream(listener, space)?;
        for voice in 0..self.voices.len() {
            let Some(playing) = &mut self.voices[voice] else { continue };
            if self.desk.finished(voice) == playing.serial {
                self.voices[voice] = None;
                continue;
            }
            // Walls come and go in steps while people walk. The ear shouldn't notice them.
            let blocked = share(space.blocked(listener.position, playing.position, &playing.bodies));
            playing.blocked += (blocked - playing.blocked) * WALLS_FOLLOW;
            let heard = heard(listener, playing.position, playing.level_db, playing.size, playing.blocked, &self.bank);
            playing.age += playing.speed;
            playing.weight = heard.level_db + playing.sample.left_db(playing.age) + playing.priority_db;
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

    /// Name of the sound an event makes, and its strength. `None` if it is too weak to hear.
    fn resolve<'a>(&'a self, event: &'a Event) -> Result<Option<(&'a str, f64)>, AudioError> {
        let refuse = |message: String| Err(AudioError::Invalid(format!("event {}: {message}", event.id)));
        if !event.position.is_finite() {
            return refuse(format!("it happened nowhere, at {}", event.position));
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
        let least = match &event.kind {
            Kind::Impact { .. } => self.bank.impact_least / self.bank.impact_reference,
            Kind::Named { .. } => 0.0,
        };
        Ok((strength > 0.0 && strength >= least).then_some((name, strength)))
    }

    fn start(&mut self, listener: &Listener, event: &Event, space: &impl Space) -> Result<(), AudioError> {
        let Some((name, strength)) = self.resolve(event)? else { return Ok(()) };
        let sound = &self.bank.sounds[name];
        // The variation comes from the event itself, so nothing has to be remembered between steps.
        let vary = |n: u64| random(mix(event.id), n);
        let level_db = sound.loudness_db + 20.0 * strength.log10().min(1.0) + sound.loudness_spread_db * vary(0);
        let Sound { size_m: size, priority_db, .. } = *sound;
        let blocked = share(space.blocked(listener.position, event.position, &event.bodies));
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
        let variants = &self.samples[name];
        let sample = variants[(mix(event.id ^ 0x5bd1_e995) % variants.len() as u64) as usize].clone();
        let speed = 1.0 + sound.pitch_spread * vary(1);
        let Some(voice) = quietest else {
            self.dropped += 1;
            return Ok(());
        };
        self.serial += 1;
        let serial = self.serial;
        self.order(Order::Start { voice, serial, sample: sample.clone(), speed, reach: heard.reach() })?;
        // Taken over before it made any sound.
        self.dropped += u64::from(self.voices[voice].as_ref().is_some_and(|old| old.age == 0.0));
        self.voices[voice] = Some(Playing {
            serial,
            position: event.position,
            level_db,
            size,
            priority_db,
            bodies: event.bodies.clone(),
            blocked,
            sample,
            speed,
            age: 0.0,
            weight,
        });
        Ok(())
    }
}

/// What a [`Space`] says, made safe: a share from 0 to 1. Not a number counts as nothing in the way.
fn share(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) }
}

/// Half as loud, 6 dB less, at twice the distance, as in the open. To the right of the listener is their own +X.
fn heard(listener: &Listener, source: DVec3, level_db: f64, size: f64, blocked: f64, bank: &Bank) -> Heard {
    let line = listener.rotation.inverse() * (source - listener.position);
    let distance = line.length();
    if !distance.is_finite() {
        return Heard { level_db: f64::NEG_INFINITY, pan: 0.0, cutoff_hz: bank.walls.cutoff_hz };
    }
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
