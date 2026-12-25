//! Published wind formulas. Each function names its source.

/// Von Karman's constant, as IEC 61400-1 uses it.
pub const KARMAN: f64 = 0.4;
/// Turning of the Earth at 43 degrees latitude, 1/s. Only sets how deep the windy layer is.
const CORIOLIS: f64 = 1e-4;
/// Height at which wind speed is quoted, metres.
pub const REFERENCE_HEIGHT: f64 = 10.0;

/// Drag coefficient of the open sea at 10 m: J. R. Garratt (1977), "Review of Drag Coefficients over Oceans
/// and Continents", Monthly Weather Review 105, measured from 4 to 21 m/s. In stronger wind it levels off at 0.0025:
/// M. A. Donelan et al. (2004), "On the limiting aerodynamic roughness of the ocean in very strong winds",
/// Geophysical Research Letters 31.
pub fn sea_drag(speed_10m: f64) -> f64 {
    const CALM: f64 = 0.75e-3;
    const ROOM: f64 = 2.5e-3 - CALM;
    let garratt = 0.067e-3 * speed_10m;
    // Bends over smoothly: garratt / (1 + (garratt / ROOM)^8)^(1/8).
    let share = garratt / ROOM;
    let fourth = share * share * share * share;
    CALM + garratt / (1.0 + fourth * fourth).sqrt().sqrt().sqrt()
}

/// The mean wind above one kind of surface, at one speed.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    speed_10m: f64,
    /// How hard the wind drags on the surface, as a speed.
    pub friction: f64,
    per_roughness: f64,
    per_depth: f64,
    per_reference: f64,
}

impl Profile {
    pub fn over_sea(speed_10m: f64) -> Self {
        let root = sea_drag(speed_10m).sqrt();
        // The logarithmic profile with this drag at 10 m.
        Self::new(speed_10m, REFERENCE_HEIGHT / libm::expm1(KARMAN / root))
    }

    pub fn over_land(speed_10m: f64, roughness: f64) -> Self {
        Self::new(speed_10m, roughness)
    }

    fn new(speed_10m: f64, roughness: f64) -> Self {
        let friction = KARMAN * speed_10m / libm::log1p(REFERENCE_HEIGHT / roughness);
        // Deaves and Harris (1978): the windy layer is u* / (6 f) deep. Never 0, so that calm air needs no special case.
        let per_depth = 6.0 * CORIOLIS / friction.max(1e-6);
        let mut profile = Self { speed_10m, friction, per_roughness: 1.0 / roughness, per_depth, per_reference: 1.0 };
        profile.per_reference = 1.0 / profile.shape(REFERENCE_HEIGHT);
        profile
    }

    /// Mean speed at `height` metres above the surface. Zero at the surface and below.
    ///
    /// Shape: D. M. Deaves and R. I. Harris (1978), "A mathematical model of the structure of strong winds",
    /// CIRIA Report 76, the basis of ESDU 82026. Near the surface it is the logarithmic law, written ln(1 + z/z0)
    /// as P. J. Richards and R. P. Hoxey (1993) do, so that it reaches 0 at the surface without a corner.
    pub fn speed(&self, height: f64) -> f64 {
        self.speed_10m * self.shape(height) * self.per_reference
    }

    fn shape(&self, height: f64) -> f64 {
        let depth = 1.0 / self.per_depth;
        let z = height.clamp(0.0, depth);
        let a = z * self.per_depth;
        libm::log1p(z * self.per_roughness) + a * (5.75 + a * (-1.875 + a * (-1.333 + a * 0.25)))
    }

    /// Strength (standard deviation) of the gusts along the wind, across it and up, m/s.
    ///
    /// At the surface: H. A. Panofsky and J. A. Dutton (1984), "Atmospheric Turbulence", neutral air:
    /// 2.39, 1.92 and 1.25 times u*. Fading with height as exp(-3 f z / u*) along the wind and exp(-2 f z / u*)
    /// across it and up: S. R. Hanna (1982), "Applications in Air Pollution Modeling".
    pub fn gusts(&self, height: f64) -> [f64; 3] {
        // f z / u*
        let depth = height.max(0.0) * self.per_depth / 6.0;
        let (along, other) = (libm::exp(-3.0 * depth), libm::exp(-2.0 * depth));
        [2.39 * along, 1.92 * other, 1.25 * other].map(|ratio| ratio * self.friction)
    }

    /// About the strongest gust anywhere above this surface, m/s: the wind at the top plus 4.5 times its spread.
    pub fn strongest(&self, gustiness: f64) -> f64 {
        self.speed(f64::MAX) + 4.5 * 2.39 * self.friction * gustiness
    }
}

/// Length scales of gusts along the wind, across it and up, metres: IEC 61400-1, turbulence annex, Kaimal model.
pub fn gust_lengths(height: f64) -> [f64; 3] {
    let scale = 0.7 * height.clamp(0.0, 60.0);
    [8.1 * scale, 2.7 * scale, 0.66 * scale]
}
