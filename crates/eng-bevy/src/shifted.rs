//! The same simulation somewhere else in the world, to check that pictures don't depend on where.

use eng_assets::AssetManifest;
use eng_core::DVec3;
use eng_ocean::{SeaState, pieces::Tank};
use eng_sim::{Came, Flying, Follow, Frame, Rise, Scenario, SimApi, SimError};
use std::path::Path;

pub struct Shifted<S> {
    sim: S,
    by: DVec3,
    scenario: Scenario,
    frame: Frame,
    flying: Vec<Flying>,
}

impl<S: SimApi> Shifted<S> {
    pub fn new(sim: S, by: DVec3) -> Self {
        let mut scenario = sim.scenario().clone();
        for camera in scenario.cameras.iter_mut().filter(|c| c.follow == Follow::World) {
            camera.position += by;
            camera.look_at += by;
            for key in &mut camera.path {
                key.position += by;
                key.look_at += by;
            }
        }
        let mut shifted = Self { sim, by, scenario, frame: Frame::default(), flying: Vec::new() };
        shifted.move_frame();
        shifted
    }

    fn move_frame(&mut self) {
        self.frame = self.sim.frame().clone();
        let Frame { objects, characters, projectiles, impacts, splashes, blown, broken, snapped, .. } = &mut self.frame;
        objects.iter_mut().chain(characters).for_each(|thing| thing.value.position += self.by);
        projectiles.iter_mut().for_each(|ball| ball.position += self.by);
        impacts.iter_mut().for_each(|impact| impact.point += self.by);
        splashes.iter_mut().for_each(|splash| splash.point += self.by);
        blown.iter_mut().for_each(|blown| blown.place += self.by);
        broken.iter_mut().for_each(|broken| broken.place += self.by);
        snapped.iter_mut().for_each(|snapped| snapped.place += self.by);
        self.flying.clear();
        self.flying.extend(self.sim.flying());
        self.flying.iter_mut().for_each(|piece| piece.place += self.by);
    }
}

impl<S: SimApi> SimApi for Shifted<S> {
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Ok(Self::new(S::load(scenario)?, DVec3::ZERO))
    }
    fn scenario(&self) -> &Scenario {
        &self.scenario
    }
    fn model(&self, object: &str) -> Option<&AssetManifest> {
        self.sim.model(object)
    }
    fn sea(&self) -> Option<&SeaState> {
        self.sim.sea()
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
        &self.flying
    }
    fn step(&mut self) -> Result<(), SimError> {
        self.sim.step()?;
        self.move_frame();
        Ok(())
    }
    fn frame(&self) -> &Frame {
        &self.frame
    }
}
