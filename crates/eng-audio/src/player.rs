use crate::bank::{Bank, HIGHEST_HZ, Sound};
use crate::limiter::Limiter;
use crate::muffle::{Cutoff, Muffle};
use crate::synth::{mix, random, samples};
use crate::weather::{Controls, WeatherSound};
use crate::*;
use kira::backend::Backend;
use kira::sound::PlaybackState;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Capacities, Decibels, Frame, Panning, PlaybackRate, Tween, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// Samples Kira works on at a time. Divides the 800 of a step, so that a sound starts with its step.
const CHUNK: usize = 160;
/// Sounds softer than this aren't started, dB.
const SILENCE: f64 = -72.0;
/// How far a sound beside the listener moves to one ear. All the way would be like a headphone with one side broken.
const SIDE: f64 = 0.8;
/// Air takes high tones away: from this distance on, metres, the highest tones fade.
const HAZE: f64 = 40.0;
/// Share of the way to a new muffling that a sound goes in one step.
const WALLS_FOLLOW: f64 = 0.15;
/// How fast a sound that has to give way fades, seconds.
const GIVE_WAY: f64 = 0.005;

/// Plays the sounds of one listener. Generic over where they go: a [`Recorder`], or the sound card with the feature
/// `speakers`.
pub struct Player<B: Backend> {
    kira: AudioManager<B>,
    bank: Bank,
    samples: BTreeMap<String, Vec<StaticSoundData>>,
    voices: Vec<Voice>,
    weather: Arc<Controls>,
}

struct Voice {
    track: TrackHandle,
    cutoff: Arc<Cutoff>,
    playing: Option<Playing>,
}

/// A sound on its way. It stays where it began, but the listener can move and turn.
struct Playing {
    handle: StaticSoundHandle,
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

/// What reaches the ear of a sound.
#[derive(Clone, Copy, Debug)]
struct Heard {
    level_db: f64,
    pan: f64,
    cutoff_hz: f64,
}

fn failed(error: impl std::fmt::Display) -> AudioError {
    AudioError::Output(error.to_string())
}

impl Player<Recorder> {
    /// Without a sound card. Every [`Player::step`] adds 800 samples per ear to [`Player::recording`].
    pub fn record(bank: Bank) -> Result<Self, AudioError> {
        Self::new(bank, ())
    }

    /// Plays what happened in one simulation step and records that step.
    pub fn step(
        &mut self,
        listener: &Listener,
        events: &[Event],
        weather: &Weather,
        space: &impl Space,
    ) -> Result<(), AudioError> {
        self.update(listener, events, weather, space)?;
        self.kira.backend_mut().run((f64::from(RATE) * DT).round() as usize);
        Ok(())
    }

    /// Left, right, left, right..., [`RATE`] of each per second.
    pub fn recording(&mut self) -> &[f32] {
        &self.kira.backend_mut().samples
    }
}

#[cfg(feature = "speakers")]
impl Player<kira::backend::cpal::CpalBackend> {
    /// Through the sound card the system prefers.
    pub fn speakers(bank: Bank) -> Result<Self, AudioError> {
        Self::new(bank, Default::default())
    }
}

impl<B: Backend> Player<B> {
    fn new(bank: Bank, output: B::Settings) -> Result<Self, AudioError>
    where
        B::Error: std::fmt::Debug,
    {
        bank.validate()?;
        let settings = AudioManagerSettings {
            capacities: Capacities { sub_track_capacity: bank.voices, ..Default::default() },
            main_track_builder: MainTrackBuilder::new().with_built_effect(Box::new(Limiter::default())),
            internal_buffer_size: CHUNK,
            backend_settings: output,
        };
        let mut kira = AudioManager::<B>::new(settings).map_err(|e| AudioError::Output(format!("{e:?}")))?;
        let voices = (0..bank.voices)
            .map(|_| {
                let cutoff = Arc::new(Cutoff::default());
                let muffle = Box::new(Muffle::new(cutoff.clone()));
                let track = TrackBuilder::new().sound_capacity(8).with_built_effect(muffle);
                Ok(Voice { track: kira.add_sub_track(track).map_err(failed)?, cutoff, playing: None })
            })
            .collect::<Result<_, AudioError>>()?;
        let samples = bank
            .sounds
            .iter()
            .map(|(name, sound)| {
                let made = samples(name, &sound.samples)?.into_iter().map(|(sample_rate, values)| StaticSoundData {
                    sample_rate,
                    frames: values.into_iter().map(Frame::from_mono).collect(),
                    settings: StaticSoundSettings::default(),
                    slice: None,
                });
                Ok((name.clone(), made.collect()))
            })
            .collect::<Result<_, AudioError>>()?;
        let weather = Arc::new(Controls::default());
        kira.play(WeatherSound(weather.clone())).map_err(|e| AudioError::Output(format!("{e:?}")))?;
        Ok(Self { kira, bank, samples, voices, weather })
    }

    /// Sounds playing now.
    pub fn playing(&self) -> usize {
        self.voices.iter().filter(|v| v.playing.is_some()).count()
    }

    /// Call once per simulation step: starts the sounds of `events` and moves the others around the listener.
    pub fn update(
        &mut self,
        listener: &Listener,
        events: &[Event],
        weather: &Weather,
        space: &impl Space,
    ) -> Result<(), AudioError> {
        let walls = self.bank.walls;
        let covered = space.covered(listener.position);
        self.weather.set(weather, covered, &self.bank.weather, walls.quieter_db, walls.cutoff_hz);
        let tween = Tween { duration: Duration::from_secs_f64(DT), ..Default::default() };
        for voice in &mut self.voices {
            let Some(playing) = &mut voice.playing else { continue };
            if playing.handle.state() == PlaybackState::Stopped {
                voice.playing = None;
                continue;
            }
            // Walls come and go in steps while people walk. The ear shouldn't notice them.
            let blocked = space.blocked(listener.position, playing.position, &playing.bodies);
            playing.blocked += (blocked - playing.blocked) * WALLS_FOLLOW;
            let heard = heard(listener, playing.position, playing.level_db, playing.size, playing.blocked, &self.bank);
            playing.weight = heard.level_db + playing.priority_db;
            playing.handle.set_volume(heard.level_db as f32, tween);
            playing.handle.set_panning(heard.pan as f32, tween);
            voice.cutoff.set(heard.cutoff_hz);
        }
        for event in events {
            self.start(listener, event, space)?;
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
        let order = |v: &Voice| v.playing.as_ref().map_or(f64::MIN, |p| p.weight);
        let Some(voice) = self.voices.iter_mut().min_by(|a, b| order(a).total_cmp(&order(b))) else { return Ok(()) };
        if order(voice) >= weight {
            return Ok(());
        }
        if let Some(mut old) = voice.playing.take() {
            old.handle.stop(Tween { duration: Duration::from_secs_f64(GIVE_WAY), ..Default::default() });
        }
        let variants = &self.samples[name];
        let pick = &variants[(mix(event.id ^ 0x5bd1_e995) % variants.len() as u64) as usize];
        let settings = StaticSoundSettings::new()
            .volume(Value::Fixed(Decibels(heard.level_db as f32)))
            .panning(Value::Fixed(Panning(heard.pan as f32)))
            .playback_rate(Value::Fixed(PlaybackRate(1.0 + sound.pitch_spread * vary(1))))
            .fade_in_tween(None);
        voice.cutoff.start(heard.cutoff_hz);
        let handle = voice.track.play(pick.clone().with_settings(settings)).map_err(|e| failed(format!("{e:?}")))?;
        voice.playing = Some(Playing {
            handle,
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
