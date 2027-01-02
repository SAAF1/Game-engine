//! Listens to a simulation while it plays, so that a film and a window have sound.

use crate::{
    controls::Steered,
    eyes::Eyes,
    replayed::Replayed,
    scene::{Eye, seen},
};
use bevy::prelude::Resource;
use eng_assets::AssetManifest;
use eng_audio::{AudioError, Ears, Hearing, Listener, Now, RATE, Sounds, write_wav};
use eng_ocean::{SeaState, pieces::Tank};
use eng_physics::{CharacterId, World};
use eng_rules::Rules;
use eng_sim::{Came, Camera, Flying, Frame, Rise, Scenario, Sim, SimApi, SimError};
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Behaves like the simulation inside, and hears each step as soon as it is played. It changes nothing.
///
/// Don't play it ahead of the picture when somebody listens through speakers: they would hear things too early.
pub struct Heard {
    sim: Sim,
    camera: Camera,
    /// Whose ears. Without anyone they are at the camera.
    person: Option<CharacterId>,
    track: Track,
}

/// What a [`Heard`] has heard so far. It stays when that one has gone.
#[derive(Clone)]
pub struct Track(Arc<Mutex<Hearing>>);

impl Heard {
    /// The ears are at this camera of the scenario, or are those of `person`, who then looks the way the camera does.
    pub fn record(sim: Sim, sounds: Sounds, camera: &str, person: Option<&str>) -> Result<Self, String> {
        let scenario = sim.scenario();
        let found = scenario.cameras.iter().find(|one| one.name == camera);
        let camera = found.ok_or_else(|| format!("the scenario has no camera called `{camera}`"))?.clone();
        let who = |name: &str| {
            let place = sim.frame().characters.iter().position(|person| person.name == name);
            place.map(|place| sim.characters()[place]).ok_or_else(|| format!("there is nobody called `{name}`"))
        };
        let person = person.map(who).transpose()?;
        let hearing = Hearing::record(sounds, scenario).map_err(|e| e.to_string())?;
        Ok(Self { camera, person, track: Track(Arc::new(Mutex::new(hearing))), sim })
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    pub fn track(&self) -> Track {
        self.track.clone()
    }
}

impl Track {
    fn hearing(&self) -> MutexGuard<'_, Hearing> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes `seconds` of it from `start` on as a WAV file. What wasn't played is silent.
    pub fn write(&self, file: &Path, start: f64, seconds: f64) -> Result<(), String> {
        if !(start >= 0.0 && seconds >= 0.0 && (start + seconds).is_finite()) {
            return Err(format!("there is no sound of {seconds} s from {start} s on"));
        }
        // Left and right.
        let place = |time: f64| (time * f64::from(RATE)).round() as usize * 2;
        let (from, to) = (place(start), place(start + seconds));
        let hearing = self.hearing();
        let all = hearing.player().recording();
        let mut part = all[from.min(all.len())..to.min(all.len())].to_vec();
        part.resize(to - from, 0.0);
        write_wav(file, &part).map_err(|e| e.to_string())
    }
}

impl SimApi for Heard {
    /// Always fails: a scenario alone doesn't say what it sounds like.
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Err(SimError::Input(format!("{}: nobody said what it sounds like", scenario.display())))
    }
    fn scenario(&self) -> &Scenario {
        self.sim.scenario()
    }
    fn model(&self, name: &str) -> Option<&AssetManifest> {
        self.sim.model(name)
    }
    fn sea(&self) -> Option<&SeaState> {
        self.sim.sea()
    }
    fn step(&mut self) -> Result<(), SimError> {
        self.sim.step()?;
        let Eye { position, rotation, .. } = seen(&self.camera, self.sim.frame());
        let ears = match self.person {
            Some(who) => Ears::Person { who, rotation },
            None => Ears::Place(Listener { position, rotation }),
        };
        let heard = self.track.hearing().step(&Now::of(&self.sim, ears));
        heard.map(drop).map_err(|e| SimError::Input(format!("the sound failed: {e}")))
    }
    fn frame(&self) -> &Frame {
        self.sim.frame()
    }
    fn loose(&self, object: &str) -> Option<&Tank> {
        self.sim.loose(object)
    }
    fn came(&self, object: &str) -> &[Came] {
        self.sim.came(object)
    }
    fn rises(&self, object: &str) -> &[Rise] {
        self.sim.rises(object)
    }
    fn flying(&self) -> &[Flying] {
        self.sim.flying()
    }
}

/// Plays what is heard. Tests make one up.
pub trait Card: Send {
    /// Call it after every step.
    fn step(&mut self, now: &Now<'_, World>) -> Result<(), AudioError>;
}

impl Card for Hearing {
    fn step(&mut self, now: &Now<'_, World>) -> Result<(), AudioError> {
        Hearing::step(self, now).map(drop)
    }
}

/// Has a plain simulation inside, which is what is heard.
pub trait Inside: SimApi {
    fn inside(&self) -> &Sim;
}

impl Inside for Sim {
    fn inside(&self) -> &Sim {
        self
    }
}

impl<R: Rules> Inside for Steered<R> {
    fn inside(&self) -> &Sim {
        self.ruled().sim()
    }
}

impl Inside for Replayed {
    fn inside(&self) -> &Sim {
        self.sim()
    }
}

/// Where the picture was last seen from. Cloning it gives another handle on the same.
#[derive(Clone, Default, Resource)]
pub struct SeenFrom(Arc<Mutex<Option<Eye>>>);

impl SeenFrom {
    pub fn set(&self, eye: Eye) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(eye);
    }

    fn get(&self) -> Option<Eye> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whose ears.
pub enum Whose {
    /// Somebody's whom a player moves. They feel the wind of their own speed.
    Player(Eyes),
    /// Before the first picture nothing is heard, so that what is played before it isn't heard all at once.
    Picture(SeenFrom),
}

/// Behaves like the simulation inside, and plays each step through a sound card as soon as it is over. Without a card, or
/// when it goes away, everything else goes on.
///
/// Don't play it ahead of the picture: everything would be heard too early.
pub struct Aloud<S> {
    sim: S,
    /// `None` once it has failed, so that no sound waits for a card that never comes.
    card: Option<Box<dyn Card>>,
    whose: Whose,
    /// Where the ears were in the last step.
    last: Option<Listener>,
    say: Box<dyn FnMut(&str) + Send>,
}

impl<S: Inside> Aloud<S> {
    /// `say` gets one line if there is no sound, now or later. Fails if the card does for another reason than itself, such
    /// as a wrong file.
    pub fn new(
        sim: S,
        card: Result<Box<dyn Card>, AudioError>,
        whose: Whose,
        say: impl FnMut(&str) + Send + 'static,
    ) -> Result<Self, String> {
        let mut aloud = Self { sim, card: None, whose, last: None, say: Box::new(say) };
        match card {
            Ok(card) => aloud.card = Some(card),
            Err(AudioError::Invalid(wrong)) => return Err(wrong),
            Err(problem) => aloud.goes_silent(&problem),
        }
        Ok(aloud)
    }

    pub fn sim(&self) -> &S {
        &self.sim
    }

    fn goes_silent(&mut self, why: &AudioError) {
        self.card = None;
        (self.say)(&format!("it goes on without sound: {why}"));
    }

    fn ears(&mut self) -> Option<Ears> {
        let sim = self.sim.inside();
        match &self.whose {
            Whose::Picture(from) => {
                let Eye { position, rotation, .. } = from.get()?;
                Some(Ears::Place(Listener { position, rotation }))
            }
            Whose::Player(eyes) => {
                let now = eyes.whose(sim).zip(eyes.at(sim.frame()));
                let Some((who, Eye { position, rotation, .. })) = now else { return self.last.map(Ears::Place) };
                self.last = Some(Listener { position, rotation });
                Some(Ears::Person { who, rotation })
            }
        }
    }
}

impl<S: Inside> SimApi for Aloud<S> {
    /// Always fails: a scenario alone doesn't say what it sounds like.
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Err(SimError::Input(format!("{}: nobody said what it sounds like", scenario.display())))
    }
    fn scenario(&self) -> &Scenario {
        self.sim.scenario()
    }
    fn model(&self, name: &str) -> Option<&AssetManifest> {
        self.sim.model(name)
    }
    fn sea(&self) -> Option<&SeaState> {
        self.sim.sea()
    }
    fn step(&mut self) -> Result<(), SimError> {
        self.sim.step()?;
        if self.card.is_none() {
            return Ok(());
        }
        let Some(ears) = self.ears() else { return Ok(()) };
        let now = Now::of(self.sim.inside(), ears);
        if let Some(Err(problem)) = self.card.as_mut().map(|card| card.step(&now)) {
            self.goes_silent(&problem);
        }
        Ok(())
    }
    fn frame(&self) -> &Frame {
        self.sim.frame()
    }
    fn loose(&self, object: &str) -> Option<&Tank> {
        self.sim.loose(object)
    }
    fn came(&self, object: &str) -> &[Came] {
        self.sim.came(object)
    }
    fn rises(&self, object: &str) -> &[Rise] {
        self.sim.rises(object)
    }
    fn flying(&self) -> &[Flying] {
        self.sim.flying()
    }
}

/// The sound card the system prefers, for [`Aloud::new`].
#[cfg(feature = "speakers")]
pub fn speakers(sounds: Sounds, scenario: &Scenario) -> Result<Box<dyn Card>, AudioError> {
    Ok(Box::new(Hearing::speakers(sounds, scenario)?))
}

/// This program was built without the feature `speakers`.
#[cfg(not(feature = "speakers"))]
pub fn speakers(sounds: Sounds, scenario: &Scenario) -> Result<Box<dyn Card>, AudioError> {
    // Wrong files are told all the same.
    Hearing::record(sounds, scenario)?;
    Err(AudioError::Output("this program was built without it".into()))
}
