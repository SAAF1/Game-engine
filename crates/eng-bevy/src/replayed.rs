//! Keeps what people did in a file while they play, and plays such a file again.

use crate::eyes::{Eyes, Past};
use bevy::log::{error, info};
use eng_assets::AssetManifest;
use eng_core::DT;
use eng_input::{PlayerId, Recording};
use eng_ocean::{SeaState, pieces::Tank};
use eng_sim::{Came, Flying, Frame, Recorder, Replay, Rise, Scenario, Sim, SimApi, SimError};
use std::{
    fmt::Display,
    fs,
    path::{Path, PathBuf},
    thread::JoinHandle,
};

/// Steps between two writings: 10 s. Whoever crashes loses no more.
const EVERY: u64 = 600;

fn wrong(file: &Path, why: impl Display) -> SimError {
    SimError::Input(format!("{}: {why}", file.display()))
}

/// A recording's file, while people play.
pub(crate) struct Kept {
    file: PathBuf,
    /// For the fingerprint.
    recorder: Recorder,
    writing: Option<JoinHandle<()>>,
}

impl Kept {
    /// Fails now if nothing can be written there, and not after an hour of play. What is there stays until the first writing.
    pub fn new(file: &Path, sim: &Sim) -> Result<Self, SimError> {
        let new = beside(file);
        fs::write(&new, "").and_then(|()| fs::remove_file(&new)).map_err(|why| wrong(file, why))?;
        Ok(Self { file: file.into(), recorder: Recorder::new(sim), writing: None })
    }

    /// Call it after every step.
    pub fn step(&mut self, sim: &Sim, recording: &Recording) -> Result<(), SimError> {
        self.recorder.observe(sim)?;
        if sim.tick().is_multiple_of(EVERY) && self.writing.as_ref().is_none_or(JoinHandle::is_finished) {
            // A long one takes longer than a picture has.
            let (recording, file) = (recording.clone(), self.file.clone());
            self.writing = Some(std::thread::spawn(move || write(&recording, &file)));
        }
        Ok(())
    }

    /// The last writing. Only a run that ended well has a fingerprint.
    pub fn close(mut self, sim: &Sim, mut recording: Recording, well: bool) {
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
        if well && let Ok(report) = self.recorder.report(sim) {
            recording.set_fingerprint(Some(report.fingerprint));
        }
        write(&recording, &self.file);
    }
}

/// Where a file is written before it takes its place, so that none is ever there by half.
fn beside(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".new");
    name.into()
}

fn write(recording: &Recording, file: &Path) {
    let new = beside(file);
    let text = recording.to_ron().map_err(|why| why.to_string());
    let done = text.and_then(|text| {
        fs::write(&new, text).and_then(|()| fs::rename(&new, file)).map_err(|why| why.to_string())
    });
    // Nobody should have to stop playing for this.
    if let Err(why) = done {
        error!("the recording can't be written to {}: {why}", file.display());
    }
}

/// Plays a recording again in a plain simulation.
pub struct Replayed {
    sim: Sim,
    recording: &'static Recording,
    replay: Replay<'static>,
    /// For the fingerprint, if the recording has one.
    recorder: Option<Recorder>,
    past: Past,
}

impl Replayed {
    /// The recording stays in memory until the program ends.
    pub fn open(scenario: &Path, recording: &Path) -> Result<Self, SimError> {
        let text = fs::read_to_string(recording).map_err(|why| wrong(recording, why))?;
        let recording = Recording::from_ron(&text).map_err(|why| wrong(recording, why))?;
        let mut sim = Sim::load(scenario)?;
        let recording: &'static Recording = Box::leak(Box::new(recording));
        let replay = Replay::new(&mut sim, recording)?;
        let past = Past::default();
        past.keep(&sim, None);
        let recorder = recording.fingerprint().map(|_| Recorder::new(&sim));
        Ok(Self { sim, recording, replay, recorder, past })
    }

    pub fn eyes(&self, player: PlayerId) -> Result<Eyes, SimError> {
        self.past.eyes(&self.sim, player)
    }

    /// How long the recording is.
    pub fn seconds(&self) -> f64 {
        self.recording.steps() as f64 * DT
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }
}

impl SimApi for Replayed {
    /// Refused: a scenario alone doesn't say what anybody did.
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Err(wrong(scenario, "a replay needs a recording too"))
    }

    fn step(&mut self) -> Result<(), SimError> {
        if self.replay.is_over() {
            return Err(SimError::Input("the recording ends here".into()));
        }
        self.replay.give(&mut self.sim)?;
        self.sim.step()?;
        self.past.keep(&self.sim, None);
        let Some(recorder) = &mut self.recorder else { return Ok(()) };
        recorder.observe(&self.sim)?;
        if self.replay.is_over() {
            let (ends, wanted) = (recorder.report(&self.sim)?.fingerprint, self.recording.fingerprint());
            if wanted != Some(&ends) {
                let wanted = wanted.unwrap_or_default();
                return Err(SimError::Input(format!("the replay ended with {ends}, the recording with {wanted}")));
            }
            info!("the replay ended as the recording did");
        }
        Ok(())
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
