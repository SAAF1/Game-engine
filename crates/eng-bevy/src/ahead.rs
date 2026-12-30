//! Plays a simulation in a thread of its own, a few steps ahead of the picture.
//!
//! While one picture is drawn, the steps for the next are already worked out. The frames are the same as without it.

use crate::{
    play::{Player, Trails},
    stats::time,
    water::{LooseTrail, Noted},
};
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
    /// The loose water of that step, for [`Ahead::player`].
    noted: Option<Noted>,
    coming: Receiver<Result<(Frame, Option<Noted>), SimError>>,
    of: PhantomData<fn() -> S>,
}

impl<S: SimApi + Send + 'static> Ahead<S> {
    pub fn new(mut sim: S) -> Self {
        let scenario = sim.scenario().clone();
        let names = scenario.objects.iter().map(|object| &object.name);
        let names = names.chain(scenario.characters.iter().map(|person| &person.name));
        let models = names.filter_map(|name| Some((name.clone(), sim.model(name)?.clone()))).collect();
        let (sea, frame) = (sim.sea().cloned(), sim.frame().clone());
        let mut trails = Trails::default();
        let mut note = move |sim: &S| {
            trails.record(sim.frame());
            trails.3.record(sim, &trails.2);
            trails.3.newest()
        };
        let noted = note(&sim);
        let (send, coming) = sync_channel(STEPS);
        std::thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                loop {
                    let working = time(11);
                    let next = sim.step().map(|()| (sim.frame().clone(), note(&sim)));
                    drop(working);
                    let over = next.is_err();
                    if send.send(next).is_err() || over {
                        return;
                    }
                }
            })
            .expect("the system can start a thread");
        Self { scenario, models, sea, frame, noted, coming, of: PhantomData }
    }

    /// Plays it with the loose water that the thread noted down at each step.
    pub fn player(self) -> Player<Self> {
        Player::noting(self, |ahead, _, trail: &mut LooseTrail| {
            if let Some(noted) = ahead.noted.clone() {
                trail.take(noted);
            }
        })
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
        let added = || self.frame.there().iter().find(|born| born.text() == name)?.model.as_deref();
        self.models.get(name).or_else(added)
    }
    fn sea(&self) -> Option<&SeaState> {
        self.sea.as_ref()
    }
    fn step(&mut self) -> Result<(), SimError> {
        let _waiting = time(10);
        let stopped = |_| SimError::Input("the simulation stopped after a problem".into());
        (self.frame, self.noted) = self.coming.recv().map_err(stopped)??;
        Ok(())
    }
    fn frame(&self) -> &Frame {
        &self.frame
    }
    // A picture needs the water as it was at its own step, which the thread has left behind. See `player`.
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

    /// A ship so low in the water that it comes over her rail at once.
    #[test]
    fn hands_the_loose_water_over() {
        // In a text file, Windows' backslashes would mean something else.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..").replace('\\', "/");
        let text = format!(
            "#![enable(implicit_some)]
            (seed: 1, duration: 9.0, sea: \"{root}/scenarios/seas_strong.sea.ron\", objects: [(name: \"hull\", body: (
            kind: Dynamic, layer: Hull, shape: FromModel, pose: (position: (0.0, -4.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
            motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 344723.0, center_of_mass: None, friction: 0.8,
            restitution: 0.0, continuous: false), float: None, model: \"{root}/assets/cooked/test_ship/test_ship\",
            loose: ())], characters: [], events: [], cameras: [], shots: [])"
        );
        let file = std::env::temp_dir().join(format!("ahead-{}.scenario.ron", std::process::id()));
        std::fs::write(&file, text).unwrap();
        let mut plain = Player::new(eng_sim::Sim::load(&file).unwrap());
        let mut ahead = Ahead::<eng_sim::Sim>::load(&file).unwrap().player();
        std::fs::remove_file(&file).unwrap();
        for step in 1..=60 {
            plain.step(&mut Default::default()).unwrap();
            ahead.step(&mut Default::default()).unwrap();
            if step % 20 == 0 {
                let [a, b] = [plain.trails(), ahead.trails()].map(|trails| {
                    let newest = trails.3.0.back().unwrap();
                    format!("{} {:?} {:?}", newest.time, newest.each[0].moment, trails.3.1)
                });
                assert!(a == b, "different after {step} steps");
            }
        }
        assert!(plain.trails().3.pieces() > 0);
    }
}
