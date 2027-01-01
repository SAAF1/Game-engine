//! Plays the scene in `scene/`, and what someone in it hears. Everything about the scene is in those files.

use eng_audio::*;
use eng_core::*;
use eng_sim::{Sim, SimApi};
use std::path::{Path, PathBuf};

pub type Problem = Box<dyn std::error::Error>;

/// The files of this scene, beside the source.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scene")
}

/// The running scene, heard by its first person.
pub struct Play {
    pub sim: Sim,
    hearing: Hearing,
}

impl Play {
    /// Reads `land.*.ron` in `folder`. Every wrong name in them is a problem here, not later.
    pub fn load(folder: &Path) -> Result<Self, Problem> {
        Self::with(folder, Sounds::load(folder)?)
    }

    /// The same with other sounds.
    pub fn with(folder: &Path, sounds: Sounds) -> Result<Self, Problem> {
        let sim = Sim::load(&folder.join("land.scenario.ron"))?;
        Ok(Self { hearing: Hearing::record(sounds, sim.scenario())?, sim })
    }

    /// Steps there are in the whole scene.
    pub fn steps(&self) -> u64 {
        (self.sim.scenario().duration / DT).round() as u64
    }

    pub fn player(&self) -> &Player {
        self.hearing.player()
    }

    /// One step of the simulation and its sound. `rotation` is where the listener looks.
    pub fn step(&mut self, rotation: DQuat) -> Result<(), Problem> {
        self.sim.step()?;
        let who = self.sim.characters()[0];
        self.hearing.step(&Now::of(&self.sim, Ears::Person { who, rotation }))?;
        Ok(())
    }
}
