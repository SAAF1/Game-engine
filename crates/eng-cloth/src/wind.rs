use eng_env::Moment;
use glam::DVec3;

/// Standard sea-level dry air density at 15 deg C, kg/m^3.
pub const STANDARD_AIR_DENSITY_KG_M3: f64 = 1.225;

/// Air velocity field sampled by cloth triangles and rope segments.
pub trait WindField {
    /// Wind velocity in m/s at world `position` for an element of characteristic `size_m`.
    fn wind_at(&self, position: DVec3, size_m: f64) -> DVec3;

    /// Local air density, kg/m^3. Defaults to ISA sea-level standard (`1.225 kg/m^3`).
    fn air_density(&self) -> f64 {
        STANDARD_AIR_DENSITY_KG_M3
    }
}

/// Spatially uniform wind (useful for analytical validation tests and simple scenes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UniformWind {
    pub velocity: DVec3,
    pub air_density_kg_m3: f64,
}

impl UniformWind {
    pub const CALM: Self = Self { velocity: DVec3::ZERO, air_density_kg_m3: STANDARD_AIR_DENSITY_KG_M3 };

    pub fn new(velocity: DVec3) -> Self {
        Self { velocity, air_density_kg_m3: STANDARD_AIR_DENSITY_KG_M3 }
    }
}

impl WindField for UniformWind {
    fn wind_at(&self, _position: DVec3, _size_m: f64) -> DVec3 {
        self.velocity
    }

    fn air_density(&self) -> f64 {
        self.air_density_kg_m3
    }
}

/// Bridges an [`eng_env::Moment`] (land or sea wind, height profile, and turbulent gusts)
/// directly into the cloth and rope solver.
pub struct EnvWind<'a> {
    moment: &'a Moment<'a>,
    /// Ground or calm-water reference elevation, metres.
    pub surface_y: f64,
    /// Air density, kg/m^3.
    pub air_density_kg_m3: f64,
}

impl<'a> EnvWind<'a> {
    pub fn new(moment: &'a Moment<'a>, surface_y: f64) -> Self {
        Self { moment, surface_y, air_density_kg_m3: STANDARD_AIR_DENSITY_KG_M3 }
    }

    /// Samples local rain and drying rates from `eng-env` at `position`, useful for updating cloth wetness.
    pub fn weather_at(&self, position: DVec3) -> eng_env::Weather {
        self.moment.weather(position, self.surface_y)
    }
}

impl WindField for EnvWind<'_> {
    fn wind_at(&self, position: DVec3, size_m: f64) -> DVec3 {
        self.moment.wind(position, self.surface_y, size_m)
    }

    fn air_density(&self) -> f64 {
        self.air_density_kg_m3
    }
}
