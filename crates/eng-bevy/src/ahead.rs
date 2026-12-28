//! Plays a simulation in a thread of its own, a few steps ahead of the picture.
//!
//! While one picture is drawn, the steps for the next are already worked out. The frames are the same as without it.

use eng_assets::AssetManifest;
use eng_ocean::{SeaState, pieces::Tank};
use eng_sim::{Came, Flying, Frame, Rise, Scenario, SimApi, SimError};
use std::{
    collections::HashMap,
    marker::PhantomData,
    path::Path,
    sync::mpsc::{Receiver, sync_channel},
};

/// How many steps may wait to be shown: the most that one slow picture plays, see `play::LONGEST_CATCH_UP`.
const STEPS: usize = 6;

/// Never for a simulation that a player steers: it can take no input, and would feel it up to [`STEPS`] late.
///
/// Behaves like the simulation inside. The thread ends when this is dropped, or with the first problem.
pub struct Ahead<S> {
    scenario: Scenario,
    models: HashMap<String, AssetManifest>,
    sea: Option<SeaState>,
    frame: Frame,
    coming: Receiver<Result<Frame, SimError>>,
    of: PhantomData<fn() -> S>,
}

impl<S: SimApi + Send + 'static> Ahead<S> {
    pub fn new(mut sim: S) -> Self {
        let scenario = sim.scenario().clone();
        let names = scenario.objects.iter().map(|object| &object.name);
        let names = names.chain(scenario.characters.iter().map(|person| &person.name));
        let models = names.filter_map(|name| Some((name.clone(), sim.model(name)?.clone()))).collect();
        let (sea, frame) = (sim.sea().cloned(), sim.frame().clone());
        let (send, coming) = sync_channel(STEPS);
        std::thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                loop {
                    let next = sim.step().map(|()| sim.frame().clone());
                    let over = next.is_err();
                    if send.send(next).is_err() || over {
                        return;
                    }
                }
            })
            .expect("the system can start a thread");
        Self { scenario, models, sea, frame, coming, of: PhantomData }
    }
}

impl<S: SimApi + Send + 'static> SimApi for Ahead<S> {
    fn load(scenario: &Path) -> Result<Self, SimError> {
        S::load(scenario).map(Self::new)
    }
    fn scenario(&self) -> &Scenario {
        &self.scenario
    }
    fn model(&self, name: &str) -> Option<&AssetManifest> {
        self.models.get(name)
    }
    fn sea(&self) -> Option<&SeaState> {
        self.sea.as_ref()
    }
    fn step(&mut self) -> Result<(), SimError> {
        let stopped = |_| SimError::Input("the simulation stopped after a problem".into());
        self.frame = self.coming.recv().map_err(stopped)??;
        Ok(())
    }
    fn frame(&self) -> &Frame {
        &self.frame
    }
    // A picture needs the water as it was at its own step, which the thread has left behind.
    fn loose(&self, _object: &str) -> Option<&Tank> {
        None
    }
    fn came(&self, _object: &str) -> &[Came] {
        &[]
    }
    fn rises(&self, _object: &str) -> &[Rise] {
        &[]
    }
    fn flying(&self) -> &[Flying] {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_sim::fake::FakeSim;

    #[test]
    fn gives_the_same_frames() {
        let file = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/fake.scenario.ron"));
        let (mut plain, mut ahead) = (FakeSim::load(file).unwrap(), Ahead::<FakeSim>::load(file).unwrap());
        for _ in 0..100 {
            assert_eq!(format!("{:?}", plain.frame()), format!("{:?}", ahead.frame()));
            plain.step().unwrap();
            ahead.step().unwrap();
        }
    }
}
