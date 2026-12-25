use crate::{EnvError, wind::Profile};
use serde::{Deserialize, Serialize};

/// Weather over time for one area, loaded from `*.weather.ron`. [`Climate::from_ron`] checks it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Climate {
    pub surface: Surface,
    #[serde(default)]
    pub changes: Changes,
    /// Conditions in order of time. Between two entries everything changes smoothly.
    /// Before the first and after the last, that entry holds.
    pub timeline: Vec<Conditions>,
}

/// What the wind blows over. Decides how fast wind grows with height and how strong gusts are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Surface {
    /// Open water. Waves make it rougher as the wind grows.
    Sea,
    /// `roughness_m`, metres: 0.005 smooth ground, 0.03 open grass, 0.1 low crops, 0.25 high crops, 0.5 bushes and
    /// scattered buildings, 1 forest or suburb, 2 city centre. (J. Wieringa 1992, after A. G. Davenport.)
    Land { roughness_m: f64 },
}

impl Surface {
    pub(crate) fn profile(self, speed_10m: f64) -> Profile {
        match self {
            Surface::Sea => Profile::over_sea(speed_10m),
            Surface::Land { roughness_m } => Profile::over_land(speed_10m, roughness_m),
        }
    }
}

/// Files that could give more than this are refused, m/s. Tornadoes reach about 140.
const STRONGEST_GUST: f64 = 200.0;

/// Random changes on top of the timeline. They average out to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    /// 0 follows the timeline exactly. At 1, wind and rain mostly vary by half, and at times fall to almost
    /// nothing or double.
    pub amount: f64,
    /// Time between unrelated wind speeds, hours.
    pub hours: f64,
    /// Size of clouded and rainy patches, kilometres.
    pub patch_km: f64,
}

impl Default for Changes {
    fn default() -> Self {
        Self { amount: 0.0, hours: 2.0, patch_km: 10.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conditions {
    /// Hours of simulated time.
    pub hour: f64,
    /// Mean over 10 minutes, 10 m above the surface, without gusts, m/s.
    pub wind_speed_10m: f64,
    /// Where the air moves to, degrees clockwise from north (-Z), as for waves. Turns the short way round.
    pub wind_heading_deg: f64,
    /// Strength of gusts. 1 is what the published formulas give for this wind and surface.
    #[serde(default = "one")]
    pub gustiness: f64,
    /// Share of the sky covered, 0 to 1.
    pub cloud_cover: f64,
    pub rain_mm_h: f64,
    /// How far one could see if it didn't rain: haze and fog, metres.
    pub clear_visibility_m: f64,
    /// 2 m above the surface.
    pub temperature_c: f64,
    /// Relative humidity, 0 to 1.
    pub humidity: f64,
}

fn one() -> f64 {
    1.0
}

/// Weather files that come with the engine, as (name, text).
pub const PRESETS: [(&str, &str); 6] = [
    ("calm", include_str!("../presets/calm.weather.ron")),
    ("breeze", include_str!("../presets/breeze.weather.ron")),
    ("fog", include_str!("../presets/fog.weather.ron")),
    ("gale", include_str!("../presets/gale.weather.ron")),
    ("storm", include_str!("../presets/storm.weather.ron")),
    ("passing-front", include_str!("../presets/passing-front.weather.ron")),
];

impl Climate {
    /// Reads and checks the text of a `*.weather.ron` file.
    pub fn from_ron(text: &str) -> Result<Self, EnvError> {
        let climate: Self = ron::from_str(text).map_err(|e| EnvError::Invalid(e.to_string()))?;
        climate.validate()?;
        Ok(climate)
    }

    /// One of [`PRESETS`].
    pub fn preset(name: &str) -> Result<Self, EnvError> {
        let found = PRESETS.iter().find(|(known, _)| *known == name);
        Self::from_ron(found.ok_or_else(|| EnvError::Invalid(format!("no weather preset called {name:?}")))?.1)
    }

    pub fn validate(&self) -> Result<(), EnvError> {
        // Every test is written so that NaN fails it.
        let within = |place: &str, name: &str, value: f64, low: f64, high: f64| {
            if value >= low && value <= high {
                Ok(())
            } else {
                Err(EnvError::Invalid(format!("{place}{name} must be from {low} to {high}, not {value}")))
            }
        };
        if let Surface::Land { roughness_m } = self.surface {
            within("", "roughness_m", roughness_m, 1e-5, 3.0)?;
        }
        let Changes { amount, hours, patch_km } = self.changes;
        within("changes: ", "amount", amount, 0.0, 1.0)?;
        within("changes: ", "hours", hours, 0.5, 1000.0)?;
        within("changes: ", "patch_km", patch_km, 1.0, 1000.0)?;
        if self.timeline.is_empty() {
            return Err(EnvError::Invalid("timeline needs at least one entry".into()));
        }
        for (i, now) in self.timeline.iter().enumerate() {
            let place = format!("timeline entry {i}: ");
            for (name, value, low, high) in [
                ("hour", now.hour, -1e6, 1e6),
                ("wind_speed_10m", now.wind_speed_10m, 0.0, 60.0),
                ("wind_heading_deg", now.wind_heading_deg, -360.0, 360.0),
                ("gustiness", now.gustiness, 0.0, 3.0),
                ("cloud_cover", now.cloud_cover, 0.0, 1.0),
                ("rain_mm_h", now.rain_mm_h, 0.0, 200.0),
                ("clear_visibility_m", now.clear_visibility_m, 10.0, 300_000.0),
                ("temperature_c", now.temperature_c, -60.0, 60.0),
                ("humidity", now.humidity, 0.0, 1.0),
            ] {
                within(&place, name, value, low, high)?;
            }
            if now.rain_mm_h > 0.0 && now.cloud_cover < 0.5 {
                return Err(EnvError::Invalid(format!("{place}rain needs cloud_cover of at least 0.5")));
            }
            let speed = now.wind_speed_10m * (1.0 + amount);
            let strongest = self.surface.profile(speed).strongest(now.gustiness);
            if strongest > STRONGEST_GUST {
                return Err(EnvError::Invalid(format!(
                    "{place}gusts could reach {strongest:.0} m/s high up, above the limit of {STRONGEST_GUST}: lower \
                     wind_speed_10m, gustiness, roughness_m or the amount of changes"
                )));
            }
            if i > 0 && now.hour - self.timeline[i - 1].hour < 0.25 {
                let message = format!("{place}must come at least a quarter of an hour after the one before");
                return Err(EnvError::Invalid(message));
            }
        }
        Ok(())
    }

    /// The timeline at `hour`, without random changes.
    pub fn conditions(&self, hour: f64) -> Conditions {
        let next = self.timeline.partition_point(|c| c.hour <= hour);
        let (Some(a), Some(b)) = (next.checked_sub(1).map(|i| self.timeline[i]), self.timeline.get(next)) else {
            let nearest = if next == 0 { self.timeline[0] } else { self.timeline[next - 1] };
            return Conditions { hour, ..nearest };
        };
        let s = crate::noise::fade((hour - a.hour) / (b.hour - a.hour));
        let mix = |x: f64, y: f64| x + (y - x) * s;
        let turn = b.wind_heading_deg - a.wind_heading_deg;
        let turn = turn - 360.0 * libm::round(turn / 360.0);
        Conditions {
            hour,
            wind_speed_10m: mix(a.wind_speed_10m, b.wind_speed_10m),
            wind_heading_deg: a.wind_heading_deg + turn * s,
            gustiness: mix(a.gustiness, b.gustiness),
            cloud_cover: mix(a.cloud_cover, b.cloud_cover),
            rain_mm_h: mix(a.rain_mm_h, b.rain_mm_h),
            // Haze thins and thickens by ratio, not by metres.
            clear_visibility_m: libm::exp(mix(libm::log(a.clear_visibility_m), libm::log(b.clear_visibility_m))),
            temperature_c: mix(a.temperature_c, b.temperature_c),
            humidity: mix(a.humidity, b.humidity),
        }
    }
}
