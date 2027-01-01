//! Listens to a simulation while it plays, so that a film has sound.

use crate::scene::{Eye, seen};
use eng_assets::AssetManifest;
use eng_audio::{Ears, Hearing, Listener, Now, RATE, Sounds, write_wav};
use eng_ocean::{SeaState, pieces::Tank};
use eng_physics::CharacterId;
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
