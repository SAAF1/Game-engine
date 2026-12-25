use crate::{OceanError, SeaState, WaterSample, WaterSurface};

/// The sea every simulation and picture shares. Built in task O1.
#[derive(Clone, Debug)]
pub struct GerstnerOcean {
    sea: SeaState,
}

impl GerstnerOcean {
    pub fn new(sea: SeaState) -> Result<Self, OceanError> {
        if sea.waves.is_empty() {
            Ok(Self { sea })
        } else {
            Err(OceanError::Invalid("waves are not built yet (task O1); use a sea with no waves".into()))
        }
    }

    pub fn sea(&self) -> &SeaState {
        &self.sea
    }
}

impl WaterSurface for GerstnerOcean {
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample {
        crate::FlatWater::default().sample(x, z, t)
    }
}
