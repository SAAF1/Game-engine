//! Plays the scene in `scene/`, and what someone in it hears. Everything about the scene is in those files.

use eng_audio::*;
use eng_core::*;
use eng_env::{Climate, Environment};
use eng_physics::PhysicsApi;
use eng_sim::{Sim, SimApi};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Problem = Box<dyn std::error::Error>;

/// From the ears down to the ground, as a share of someone's height.
const EARS: f64 = 0.94;

/// The files of this scene, beside the source.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scene")
}

/// The running scene, heard by its first person.
pub struct Play {
    pub sim: Sim,
    pub player: Player,
    environment: Environment,
    foley: Foley,
}

impl Play {
    /// Reads `land.*.ron` in `folder`. Every wrong name in them is a problem here, not later.
    pub fn load(folder: &Path) -> Result<Self, Problem> {
        Self::with(folder, Bank::load(&folder.join("land.sounds.ron"))?)
    }

    /// The same with other sounds.
    pub fn with(folder: &Path, bank: Bank) -> Result<Self, Problem> {
        let sim = Sim::load(&folder.join("land.scenario.ron"))?;
        let climate = Climate::from_ron(&std::fs::read_to_string(folder.join("land.weather.ron"))?)?;
        let surfaces = std::fs::read_to_string(folder.join("land.surfaces.ron"))?;
        let mut surfaces: BTreeMap<String, String> = ron::from_str(&surfaces)?;
        let mut foley = Foley::new(&bank);
        for (object, body) in sim.scenario().objects.iter().zip(sim.bodies()) {
            let name = &object.name;
            let material = surfaces.remove(name).ok_or(format!("land.surfaces.ron leaves out `{name}`"))?;
            foley.made_of(*body, &material)?;
        }
        if let Some(name) = surfaces.keys().next() {
            return Err(format!("land.surfaces.ron: there is no object called `{name}`").into());
        }
        let environment = Environment::new(climate, sim.scenario().seed)?;
        Ok(Self { player: Player::record(bank)?, sim, environment, foley })
    }

    /// Steps there are in the whole scene.
    pub fn steps(&self) -> u64 {
        (self.sim.scenario().duration / DT).round() as u64
    }

    /// One step of the simulation and its sound. `rotation` is where the listener looks.
    pub fn step(&mut self, rotation: DQuat) -> Result<(), Problem> {
        self.sim.step()?;
        let world = self.sim.physics();
        let events = self.foley.listen(world, self.sim.characters(), self.sim.tick());
        let me = world.character(self.sim.characters()[0])?;
        let position = me.position + DVec3::Y * EARS * me.height;
        let moment = self.environment.at(self.sim.frame().time);
        // The wind past an ear: the air's own, less the listener's way through it.
        let air = moment.wind(position, me.position.y, 0.2) - me.velocity;
        let weather = Weather { wind: air.length(), rain_mm_h: moment.weather(position, me.position.y).rain_mm_h };
        self.player.step(&Listener { position, rotation }, &events, &weather, &Physical { world, ignore: &[] })?;
        Ok(())
    }
}
