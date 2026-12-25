//! One field of wind and weather, a pure function of seed, place and time. Knows nothing about rendering or physics.

mod air;
mod climate;
mod gusts;
mod noise;
mod wind;

pub use climate::{Changes, Climate, Conditions, PRESETS, Surface};

use eng_core::DVec3;
use gusts::{Gusts, Table};
use noise::{bounded2, fade, seed_of};
use wind::Profile;

#[derive(Debug, thiserror::Error)]
pub enum EnvError {
    #[error("{0}")]
    Invalid(String),
}

/// Wind and weather for all places and times. Nothing in it ever changes, so any thread can ask in any order.
#[derive(Clone, Debug)]
pub struct Environment {
    climate: Climate,
    seed: u64,
    table: Table,
}

/// The wind and weather at one time. Make one per step and ask it about as many places as you like.
#[derive(Clone, Debug)]
pub struct Moment<'a> {
    environment: &'a Environment,
    conditions: Conditions,
    /// Unit vector of the mean wind, world (x, z).
    along: [f64; 2],
    profile: Profile,
    gusts: Gusts,
    patches: [Patch; 2],
}

/// The weather at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// Share of the sky covered, 0 to 1.
    pub cloud_cover: f64,
    /// Rain reaching the surface. This wets things.
    pub rain_mm_h: f64,
    /// How fast wind and dry air dry a wet surface in the shade, mm of water per hour. Sun and spray are not in it.
    pub drying_mm_h: f64,
    /// How far one can see through haze and rain, metres.
    pub visibility_m: f64,
    /// At the height asked for.
    pub temperature_c: f64,
    /// Relative humidity near the surface, 0 to 1.
    pub humidity: f64,
}

/// One pattern of cloudy and rainy patches, drifting in a straight line.
#[derive(Clone, Copy, Debug)]
struct Patch {
    weight: f64,
    seed: u64,
    drift: [f64; 2],
}

/// Clouds drift faster than the wind at 10 m: about its speed high above, by the same height profile.
const CLOUD_SPEED: f64 = 1.5;

impl Environment {
    pub fn new(climate: Climate, seed: u64) -> Result<Self, EnvError> {
        climate.validate()?;
        Ok(Self { climate, seed, table: Table::new() })
    }

    /// The timeline plus the random changes in wind, which are the same for the whole area.
    fn conditions(&self, time: f64) -> Conditions {
        let hour = time / 3600.0;
        let mut now = self.climate.conditions(hour);
        let changes = self.climate.changes;
        let [speed, heading] = bounded2(seed_of(self.seed, 1, 0), [hour / changes.hours, 0.5]);
        now.wind_speed_10m *= 1.0 + changes.amount * speed;
        now.wind_heading_deg += changes.amount * 45.0 * heading;
        now
    }

    /// `time` is simulated seconds, of any sign.
    pub fn at(&self, time: f64) -> Moment<'_> {
        let conditions = self.conditions(time);
        let speed = conditions.wind_speed_10m;
        let mean = |time: f64| {
            let c = self.conditions(time);
            (c.wind_speed_10m, direction(c.wind_heading_deg))
        };
        Moment {
            environment: self,
            conditions,
            along: direction(conditions.wind_heading_deg),
            profile: match self.climate.surface {
                Surface::Sea => Profile::over_sea(speed),
                Surface::Land { roughness_m } => Profile::over_land(speed, roughness_m),
            },
            gusts: Gusts::at(seed_of(self.seed, 2, 0), time, mean),
            patches: self.patches(time, mean),
        }
    }

    /// Patches live long enough to drift about three times their own size at 10 m/s, then others replace them.
    fn patches(&self, time: f64, mean: impl Fn(f64) -> (f64, [f64; 2])) -> [Patch; 2] {
        let life = self.climate.changes.patch_km * 300.0;
        let number = libm::floor(time / life);
        let next = fade(time / life - number);
        [(number, 1.0 - next), (number + 1.0, next)].map(|(number, weight)| {
            let start = number * life;
            let (speed, along) = mean(start);
            let metres = CLOUD_SPEED * speed * (time - start);
            Patch { weight, seed: seed_of(self.seed, 3, number as i64), drift: along.map(|a| a * metres) }
        })
    }
}

/// World (x, z) of a heading in degrees clockwise from north (-Z).
fn direction(heading_deg: f64) -> [f64; 2] {
    let (sin, cos) = libm::sincos(heading_deg.to_radians());
    [sin, -cos]
}

impl Moment<'_> {
    /// Mean over 10 minutes, 10 m above the surface, without gusts, m/s. Sea spectra take this number.
    pub fn wind_speed_10m(&self) -> f64 {
        self.conditions.wind_speed_10m
    }

    /// Where the mean wind blows to, as a horizontal unit vector.
    pub fn wind_direction(&self) -> DVec3 {
        DVec3::new(self.along[0], 0.0, self.along[1])
    }

    /// The wind without gusts, `height` metres above the ground or the calm water. Zero at the surface and below.
    pub fn mean_wind(&self, height: f64) -> DVec3 {
        self.wind_direction() * self.profile.speed(height)
    }

    /// Velocity of the air at a world position, gusts included, m/s.
    /// `surface_y` is the height of the ground or of the calm water there.
    /// `size` is how wide the thing in the wind is, metres: small gusts cancel out over a large surface.
    /// 0 is a point, which feels every gust, too fast for 60 steps per second in a storm.
    pub fn wind(&self, position: DVec3, surface_y: f64, size: f64) -> DVec3 {
        let height = position.y - surface_y;
        if height <= 0.0 {
            return DVec3::ZERO;
        }
        let strength = self.profile.gusts(height).map(|s| s * self.conditions.gustiness);
        let gust = self.gusts.sample(&self.environment.table, position.x, position.z, height, size);
        let along = self.profile.speed(height) + strength[0] * gust[0];
        let across = strength[1] * gust[1];
        let [x, z] = self.along;
        DVec3::new(along * x - across * z, strength[2] * gust[2], along * z + across * x)
    }

    /// `surface_y` as in [`Moment::wind`].
    pub fn weather(&self, position: DVec3, surface_y: f64) -> Weather {
        let changes = self.environment.climate.changes;
        let per_metre = 1.0 / (changes.patch_km * 1000.0);
        let mut patch = [0.0; 2];
        for p in &self.patches {
            let at = [(position.x - p.drift[0]) * per_metre, (position.z - p.drift[1]) * per_metre];
            let value = bounded2(p.seed, at);
            for (sum, value) in patch.iter_mut().zip(value) {
                *sum += p.weight * changes.amount * value;
            }
        }
        // Rain falls from the thicker patches. Neither can leave its range, because `patch` stays within -1 to 1.
        let [thick, warm] = patch;
        let now = &self.conditions;
        let cloud_cover = now.cloud_cover + thick * now.cloud_cover * (1.0 - now.cloud_cover);
        let rain_mm_h = now.rain_mm_h * (1.0 + thick);
        let near_surface = now.temperature_c + warm;
        Weather {
            cloud_cover,
            rain_mm_h,
            drying_mm_h: air::drying_mm_h(near_surface, now.humidity, self.profile.speed(2.0)),
            visibility_m: air::visibility(now.clear_visibility_m, rain_mm_h),
            temperature_c: near_surface - air::LAPSE * (position.y - surface_y - 2.0),
            humidity: now.humidity,
        }
    }
}
