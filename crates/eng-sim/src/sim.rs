use crate::*;

/// Ocean and physics running a scenario together. Built in task S1; until then loading reports that.
pub struct Sim {
    scenario: Scenario,
    sea: SeaState,
    frame: Frame,
}

impl SimApi for Sim {
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Err(SimError::Scenario {
            path: scenario.to_owned(),
            message: "eng_sim::Sim is not built yet (task S1); use fake::FakeSim".into(),
        })
    }
    fn scenario(&self) -> &Scenario {
        &self.scenario
    }
    fn model(&self, _object: &str) -> Option<&AssetManifest> {
        None
    }
    fn sea(&self) -> &SeaState {
        &self.sea
    }
    fn step(&mut self) -> Result<(), SimError> {
        Ok(())
    }
    fn frame(&self) -> &Frame {
        &self.frame
    }
}
