use crate::AudioError;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Every sound of a game and when to play it, loaded from `*.sounds.ron`. [`Bank::load`] checks it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bank {
    /// The most sounds at once. When more happen, the quietest give way.
    pub voices: usize,
    pub sounds: BTreeMap<String, Sound>,
    /// Which sound two materials make. The order of the two doesn't matter.
    pub impacts: Vec<Impact>,
    /// For pairs that aren't listed.
    pub other_impacts: String,
    /// Newton-seconds at which an impact is as loud as its sound says. Half as much is 6 dB less. From 10 times as much on
    /// loudness grows more gently, and from 1000 times on no more.
    pub impact_reference: f64,
    /// Weaker impacts make no sound. Keeps things that rest or roll from rattling.
    pub impact_least: f64,
    /// How strongly a hit gets lower with the mass of what fell: the power of the mass that the pitch falls with. At 0.33
    /// it falls as the size grows, as it does for things of one shape. 0 turns it off.
    #[serde(default)]
    pub pitch_falls: f64,
    /// Things of this mass, kg, sound as the samples do.
    #[serde(default = "a_crate")]
    pub pitch_mass_kg: f64,
    pub walls: Muffling,
    pub weather: WeatherSounds,
    /// Footsteps. Without it nobody makes any.
    #[serde(default)]
    pub steps: Option<Steps>,
}

/// What people's feet sound like, for [`Foley`](crate::Foley).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    /// Metres from one footstep to the next at 1.5 m/s. Faster people take longer ones.
    pub stride_m: f64,
    /// The sound for each material under the feet. As loud as the sound says at 1.5 m/s.
    pub on: BTreeMap<String, String>,
    /// For materials that aren't listed.
    pub other: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    pub samples: Samples,
    /// Peak level 1 m away, before distance. 0 is the loudest a file can hold.
    pub loudness_db: f64,
    /// Each time it plays, it is up to this much louder or softer.
    #[serde(default)]
    pub loudness_spread_db: f64,
    /// Each time it plays, it is up to this share higher or lower.
    #[serde(default)]
    pub pitch_spread: f64,
    /// Within this distance, metres, it doesn't get louder. For large things.
    #[serde(default = "one")]
    pub size_m: f64,
    /// Counts as this much louder when sounds compete for a voice.
    #[serde(default)]
    pub priority_db: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub enum Samples {
    /// WAV files beside the bank, one of them picked each time. Two channels are mixed into one.
    Files(Vec<PathBuf>),
    /// Made when the bank loads: `variants` slightly different versions of one recipe.
    Made { recipe: Recipe, variants: u32 },
}

/// A sound from numbers: ringing tones, as struck things make, plus a burst of filtered noise.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub seconds: f64,
    #[serde(default)]
    pub modes: Vec<Mode>,
    #[serde(default)]
    pub noise: Vec<Noise>,
}

/// One tone of a struck thing.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    pub hz: f64,
    /// Seconds until it has faded by 60 dB.
    pub fade: f64,
    pub level: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Noise {
    pub low_hz: f64,
    pub high_hz: f64,
    /// Seconds until it has faded by 60 dB.
    pub fade: f64,
    pub level: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Impact {
    pub between: (String, String),
    pub sound: String,
}

/// What a wall does to a sound that is wholly behind it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Muffling {
    pub quieter_db: f64,
    /// Tones above this fade away.
    pub cutoff_hz: f64,
}

/// Levels of the continuous sounds, in the open.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherSounds {
    /// Average level of wind at 10 m/s.
    pub wind_db: f64,
    /// Average level of rain at 10 mm per hour.
    pub rain_db: f64,
}

fn a_crate() -> f64 {
    20.0
}

fn one() -> f64 {
    1.0
}

/// Upper limit of hearing, and of what our sample rate can hold, Hz.
pub(crate) const HIGHEST_HZ: f64 = 20_000.0;

impl Bank {
    /// Reads and checks a `*.sounds.ron` file. Sound files are relative to it, and are read when a
    /// [`Player`](crate::Player) is made.
    pub fn load(path: &Path) -> Result<Self, AudioError> {
        let problem = |message: String| AudioError::Invalid(format!("{}: {message}", path.display()));
        let text = std::fs::read_to_string(path).map_err(|e| problem(e.to_string()))?;
        let mut bank = Self::from_ron(&text).map_err(|e| problem(e.to_string()))?;
        let folder = path.parent().unwrap_or(Path::new(""));
        for sound in bank.sounds.values_mut() {
            if let Samples::Files(files) = &mut sound.samples {
                files.iter_mut().for_each(|file| *file = folder.join(&*file));
            }
        }
        Ok(bank)
    }

    pub fn from_ron(text: &str) -> Result<Self, AudioError> {
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let bank: Self = options.from_str(text).map_err(|e| AudioError::Invalid(e.to_string()))?;
        bank.validate()?;
        Ok(bank)
    }

    /// The sound two materials make when they meet.
    pub fn impact(&self, a: &str, b: &str) -> &str {
        let same = |i: &&Impact| {
            let (x, y) = (i.between.0.as_str(), i.between.1.as_str());
            (x, y) == (a, b) || (x, y) == (b, a)
        };
        self.impacts.iter().find(same).map_or(&self.other_impacts, |i| &i.sound)
    }

    pub fn validate(&self) -> Result<(), AudioError> {
        let refuse = |message: String| Err(AudioError::Invalid(message));
        // Written so that NaN fails too.
        let within = |place: &str, name: &str, value: f64, low: f64, high: f64| {
            if value >= low && value <= high {
                Ok(())
            } else {
                refuse(format!("{place}: {name} must be from {low} to {high}, not {value}"))
            }
        };
        within("bank", "voices", self.voices as f64, 1.0, 256.0)?;
        within("bank", "impact_reference", self.impact_reference, 1e-6, 1e9)?;
        within("bank", "impact_least", self.impact_least, 0.0, self.impact_reference)?;
        within("bank", "pitch_falls", self.pitch_falls, 0.0, 1.0)?;
        within("bank", "pitch_mass_kg", self.pitch_mass_kg, 1e-3, 1e6)?;
        within("walls", "quieter_db", self.walls.quieter_db, 0.0, 60.0)?;
        within("walls", "cutoff_hz", self.walls.cutoff_hz, 50.0, HIGHEST_HZ)?;
        within("weather", "wind_db", self.weather.wind_db, -100.0, 0.0)?;
        within("weather", "rain_db", self.weather.rain_db, -100.0, 0.0)?;
        for (name, sound) in &self.sounds {
            let place = format!("sound `{name}`");
            within(&place, "loudness_db", sound.loudness_db, -80.0, 40.0)?;
            within(&place, "loudness_spread_db", sound.loudness_spread_db, 0.0, 20.0)?;
            within(&place, "pitch_spread", sound.pitch_spread, 0.0, 0.5)?;
            within(&place, "size_m", sound.size_m, 0.1, 1000.0)?;
            within(&place, "priority_db", sound.priority_db, -100.0, 100.0)?;
            match &sound.samples {
                Samples::Files(files) if files.is_empty() => return refuse(format!("{place}: no files")),
                Samples::Files(_) => {}
                Samples::Made { recipe, variants } => {
                    within(&place, "variants", f64::from(*variants), 1.0, 32.0)?;
                    within(&place, "seconds", recipe.seconds, 0.01, 20.0)?;
                    if recipe.modes.is_empty() && recipe.noise.is_empty() {
                        return refuse(format!("{place}: a recipe needs modes or noise"));
                    }
                    for mode in &recipe.modes {
                        within(&place, "a mode's hz", mode.hz, 10.0, 15_000.0)?;
                        within(&place, "a mode's fade", mode.fade, 0.001, 60.0)?;
                        within(&place, "a mode's level", mode.level, 1e-6, 1000.0)?;
                    }
                    for noise in &recipe.noise {
                        within(&place, "low_hz", noise.low_hz, 1.0, 15_000.0)?;
                        within(&place, "high_hz", noise.high_hz, noise.low_hz, HIGHEST_HZ)?;
                        within(&place, "the noise's fade", noise.fade, 0.001, 60.0)?;
                        within(&place, "the noise's level", noise.level, 1e-6, 1000.0)?;
                    }
                }
            }
        }
        for (i, impact) in self.impacts.iter().enumerate() {
            let (a, b) = &impact.between;
            let twice = |other: &Impact| {
                let (x, y) = &other.between;
                (x, y) == (a, b) || (x, y) == (b, a)
            };
            if self.impacts[..i].iter().any(twice) {
                return refuse(format!("impacts: `{a}` and `{b}` are listed twice"));
            }
        }
        let missing = |name: &&String| !self.sounds.contains_key(*name);
        if let Some(name) = self.impacts.iter().map(|i| &i.sound).chain([&self.other_impacts]).find(missing) {
            return refuse(format!("impacts: there is no sound called `{name}`"));
        }
        if let Some(steps) = &self.steps {
            within("steps", "stride_m", steps.stride_m, 0.1, 10.0)?;
            if let Some(name) = steps.on.values().chain([&steps.other]).find(missing) {
                return refuse(format!("steps: there is no sound called `{name}`"));
            }
        }
        Ok(())
    }
}
