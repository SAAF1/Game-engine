//! The text files a look is made of, and what makes them wrong.

use super::RainDetail;
use crate::look::Quality;
use bevy::prelude::*;
use eng_sim::Light;
use serde::{Deserialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

/// `*.look.ron`: how everything is filmed.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookFile {
    /// One for each light a scenario may ask for.
    pub skies: Vec<SkyChoice>,
    pub film: Film,
    pub corners: Corners,
    pub low: Step,
    pub medium: Step,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkyChoice {
    pub light: Light,
    /// A `*.sky.ron` from `tools/sky-cooker`, relative to the look file. Or a `*.day.ron`, which has a sky for every hour:
    /// it then serves all lights that have none of their own, and a scenario's `day` says what time it is.
    pub sky: PathBuf,
    /// Camera exposure. Higher is darker, by half for each step. With a whole day of skies it is added to what suits the hour.
    pub ev100: f32,
    /// Lux of soft light from straight above that casts shadows, for skies without a sun. The sky itself is
    /// stopped by nothing yet, so without this the inside of a ship is as bright as its deck.
    #[serde(default)]
    pub overhead_lux: f32,
    /// Kilometres after which only 2% of the contrast is left. The rest is the color of the sky at the horizon.
    pub visibility_km: f32,
    /// Metres that stay free of haze. Real drizzle doesn't spare them, but a ship in the middle of the picture then keeps
    /// her blacks while the land behind her fades.
    #[serde(default)]
    pub clear_m: f32,
    /// How much of the sunlight the haze sends on, from 0 to 1. It warms the haze before far hills in the evening.
    #[serde(default)]
    pub haze_glow: f32,
    /// What the color of the haze is multiplied by. The sky at the horizon gives it, and a scanned one is often greyer than
    /// an evening should be.
    #[serde(default = "plain")]
    pub haze_tint: Vec3,
    /// Degrees above the horizon up to which the haze covers the sky too. Land then sinks into air and not into a clean sky.
    #[serde(default = "thin_band")]
    pub haze_band: f32,
    /// How much drifting mist hangs over the land from some metres up, from 0 to 1. The lowest quality leaves it out.
    #[serde(default)]
    pub mist: f32,
    /// Metres of air near the camera after which dust and salt in it have sent on two thirds of the sunlight: it shows
    /// as beams between sails and through windows then. 0 leaves them out, 300 is a dusty room, 2000 a clear evening.
    #[serde(default)]
    pub beams_m: f32,
    /// How many small clouds hang low over the horizon, in front of the scanned sky, from 0 to 1. The lowest quality leaves
    /// them out.
    #[serde(default)]
    pub low_clouds: f32,
    /// The share of the sky from which clouds throw drifting shadows, from 0 to 1. Only with a sun.
    #[serde(default)]
    pub clouds: f32,
    /// Metres up to them.
    #[serde(default = "fair_weather")]
    pub cloud_height: f32,
    /// Metres up to the clouds in the scanned sky, which then drift with the wind. Higher ones look slower. With 0 the sky
    /// stands still, as it has to with stars in it, which would drift too. The lowest quality keeps it still.
    #[serde(default)]
    pub sky_height: f32,
    /// Banks of fog that drift with the wind. The haze above thins out evenly; these have a top, edges and shadows.
    #[serde(default)]
    pub fog: Option<super::fog::FogBanks>,
    /// Lightning around the camera.
    #[serde(default)]
    pub lightning: Option<super::lightning::Thunderstorm>,
    /// How hard it rains at least, see [`super::Rain`]. `--rain` can only add to it.
    #[serde(default, alias = "drizzle")]
    pub rain: f32,
    /// How wet everything is at least, from 0 to 1. `--wet` can only add to it.
    #[serde(default)]
    pub wetness: f32,
    /// Degrees to turn the sky by, to the left. One with a sun starts from where the engine has the sun in this light,
    /// and the sunlight turns with it.
    #[serde(default)]
    pub turn: f32,
    /// In place of the film's own.
    pub grade: Option<Grade>,
    /// What that turns into when it gets dark, with a whole day of skies.
    pub night_grade: Option<Grade>,
}

impl SkyChoice {
    pub(super) fn whole_day(&self) -> bool {
        self.sky.to_str().is_some_and(|name| name.ends_with(super::day::ENDING))
    }
}

fn plain() -> Vec3 {
    Vec3::ONE
}

fn fair_weather() -> f32 {
    900.0
}

/// Just enough to hide the line where the sea ends.
fn thin_band() -> f32 {
    1.146
}

/// What a camera and its film add. 1 or 0 changes nothing, depending on the number.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Film {
    pub tone: Tone,
    pub grade: Grade,
    /// Strength of the grain in the middle tones, as a share of white.
    pub grain: f32,
    /// How much darker the edges of the picture are.
    pub dark_edges: f32,
    /// Brings back edges that smoothing over several frames softens.
    pub sharpness: f32,
}

/// How things darken each other's corners, in metres. The picture shows only the front of things.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corners {
    pub reach: f32,
    /// How deep everything is taken to be. Too little, and walls let the sky shine through them. Too much, and ropes
    /// cast wide dark bands.
    pub thickness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grade {
    pub contrast: f32,
    pub saturation: f32,
    /// What dim parts keep of their color, before `saturation`. Eyes see little color by moonlight, but do near a lamp.
    #[serde(default = "all")]
    pub dim_saturation: f32,
    /// Above 0 is warmer.
    pub warmth: f32,
    /// Share of the light that spreads in the lens. A wide bright sky lifts all blacks with it.
    pub glare: f32,
}

fn all() -> f32 {
    1.0
}

impl Grade {
    pub(super) fn mix(&self, other: &Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Self {
            contrast: mix(self.contrast, other.contrast),
            saturation: mix(self.saturation, other.saturation),
            dim_saturation: mix(self.dim_saturation, other.dim_saturation),
            warmth: mix(self.warmth, other.warmth),
            glare: mix(self.glare, other.glare),
        }
    }

    fn check(&self) -> Result<(), String> {
        within("contrast", self.contrast, 0.5, 2.0)?;
        within("saturation", self.saturation, 0.0, 2.0)?;
        within("dim_saturation", self.dim_saturation, 0.0, 1.0)?;
        within("warmth", self.warmth, -1.0, 1.0)?;
        within("glare", self.glare, 0.0, 0.5)
    }
}

fn within(name: &str, value: f32, low: f32, high: f32) -> Result<(), String> {
    let fine = (low..=high).contains(&value);
    fine.then_some(()).ok_or_else(|| format!("{name} is {value}, but must be between {low} and {high}"))
}

/// How bright light rolls off to white.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Tone {
    /// Keeps colors close to what was measured.
    Neutral,
    /// Softer highlights that lose color, like film.
    Film,
}

/// What one quality step pays for.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub smoothing: Smoothing,
    pub occlusion: Occlusion,
    pub shadows: Shadows,
    pub haze: bool,
    /// Only counts while it rains. `Few` for `low` and `Full` for `medium` if left out.
    #[serde(default)]
    pub rain: Option<RainDetail>,
    /// Whether wet floors mirror what stands on them. Only counts while something is wet. Only `medium` does if left out.
    #[serde(default)]
    pub wet_mirror: Option<bool>,
    /// How many samples a texture seen at a flat angle may take: 1, 2, 4, 8 or 16.
    pub texture_samples: u16,
    pub glare: bool,
    /// Grain, dark edges and sharpness. They share one pass.
    pub finish: bool,
}

impl Step {
    pub fn rain(&self, quality: Quality) -> RainDetail {
        self.rain.unwrap_or(match quality {
            Quality::Low => RainDetail::Few,
            Quality::Medium => RainDetail::Full,
        })
    }

    pub fn wet_mirror(&self, quality: Quality) -> bool {
        self.wet_mirror.unwrap_or(quality == Quality::Medium)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Smoothing {
    Off,
    /// Finds edges in the finished picture.
    Edges,
    /// Collects several frames. Needs everything that moves to say so.
    Frames,
}

/// Darkening where things meet, from the depth of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Occlusion {
    Off,
    Low,
    /// Another direction in each picture. Smoothing over [`Smoothing::Frames`] adds them up to `High`, with a third of
    /// its work.
    OverFrames,
    High,
    Ultra,
}

/// Bevy has four. The last one is kept for the faces of people close by.
pub const MOST_MAPS: usize = 3;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadows {
    /// Pixels along one side of each map.
    pub size: usize,
    pub maps: usize,
    /// Metres that the first map covers, and all of them together.
    pub first: f32,
    pub reach: f32,
}

/// `*.sky.ron`, written by `tools/sky-cooker`. The sun is straight ahead, at -z.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkyFile {
    #[allow(dead_code)]
    source: String,
    pub sun: Option<ScannedSun>,
    /// cd/m² for a 1 in the pictures.
    pub nits: f32,
    pub background: PathBuf,
    pub reflections: PathBuf,
    pub diffuse: PathBuf,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScannedSun {
    pub elevation: f32,
    pub lux: f32,
    pub color: Vec3,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    ron::from_str(&text).map_err(|e| format!("{}:{e}", path.display()))
}

impl LookFile {
    pub fn load(path: &Path) -> Result<Self, String> {
        let look: Self = read(path)?;
        look.check().map_err(|problem| format!("{}: {problem}", path.display()))?;
        Ok(look)
    }

    pub fn step(&self, quality: Quality) -> Step {
        match quality {
            Quality::Low => self.low,
            Quality::Medium => self.medium,
        }
    }

    fn check(&self) -> Result<(), String> {
        for (i, choice) in self.skies.iter().enumerate() {
            choice.grade.iter().chain(&choice.night_grade).try_for_each(Grade::check)?;
            if choice.night_grade.is_some() && !choice.whole_day() {
                return Err("only a whole day of skies has a use for `night_grade`".into());
            }
            within("turn", choice.turn, -360.0, 360.0)?;
            // A moonlit night is below 0.
            within("ev100", choice.ev100, -4.0, 20.0)?;
            within("visibility_km", choice.visibility_km, 0.1, 500.0)?;
            within("clear_m", choice.clear_m, 0.0, 10_000.0)?;
            if choice.clear_m >= choice.visibility_km * 1000.0 {
                return Err(format!(
                    "clear_m is {}, but must be less than the visibility of {} km, or the haze would start as a wall",
                    choice.clear_m, choice.visibility_km
                ));
            }
            within("haze_glow", choice.haze_glow, 0.0, 1.0)?;
            for part in choice.haze_tint.to_array() {
                within("haze_tint", part, 0.2, 2.0)?;
            }
            within("haze_band", choice.haze_band, 0.5, 30.0)?;
            within("mist", choice.mist, 0.0, 1.0)?;
            within("clouds", choice.clouds, 0.0, 1.0)?;
            within("cloud_height", choice.cloud_height, 100.0, 10_000.0)?;
            if choice.sky_height != 0.0 {
                within("sky_height", choice.sky_height, 500.0, 20_000.0)?;
            }
            if choice.beams_m != 0.0 {
                within("beams_m", choice.beams_m, 20.0, 100_000.0)?;
            }
            if let Some(storm) = choice.lightning {
                within("lightning: per_minute", storm.per_minute, 0.0, 60.0)?;
                within("lightning: nearest_m", storm.nearest_m, 100.0, 20_000.0)?;
                within("lightning: farthest_m", storm.farthest_m, storm.nearest_m, 30_000.0)?;
                within("lightning: height_m", storm.height_m, 100.0, 5000.0)?;
            }
            if let Some(fog) = choice.fog {
                within("fog: sight_m", fog.sight_m, 5.0, 20_000.0)?;
                within("fog: height_m", fog.height_m, 1.0, 1000.0)?;
                within("fog: cover", fog.cover, 0.0, 1.0)?;
            }
            within("low_clouds", choice.low_clouds, 0.0, 1.0)?;
            within("rain", choice.rain, 0.0, 1.0)?;
            within("wetness", choice.wetness, 0.0, 1.0)?;
            within("overhead_lux", choice.overhead_lux, 0.0, 20_000.0)?;
            if self.skies[..i].iter().any(|other| other.light == choice.light) {
                return Err(format!("two skies for {:?}", choice.light));
            }
        }
        let film = &self.film;
        film.grade.check()?;
        within("corners.reach", self.corners.reach, 0.1, 10.0)?;
        within("corners.thickness", self.corners.thickness, 0.01, 10.0)?;
        within("film.grain", film.grain, 0.0, 0.1)?;
        within("film.dark_edges", film.dark_edges, 0.0, 0.8)?;
        within("film.sharpness", film.sharpness, 0.0, 1.0)?;
        for (name, step) in [("low", &self.low), ("medium", &self.medium)] {
            let wrong = |problem: &str| Err(format!("{name}: {problem}"));
            let Shadows { size, maps, first, reach } = step.shadows;
            if !matches!(step.texture_samples, 1 | 2 | 4 | 8 | 16) {
                return wrong("texture_samples must be 1, 2, 4, 8 or 16");
            }
            if !(256..=4096).contains(&size) || !size.is_power_of_two() {
                return wrong("shadows.size must be 256, 512, 1024, 2048 or 4096");
            }
            if !(1..=MOST_MAPS).contains(&maps) {
                return wrong("shadows.maps must be 1 to 3");
            }
            // A person close by gets a map of up to 2 m in front of the first.
            if !(first > 2.0 && reach > first && reach <= 2000.0) {
                return wrong("shadows.first must be above 2 and below shadows.reach, which may be 2000 at most");
            }
        }
        Ok(())
    }
}

impl SkyFile {
    fn check(&self) -> Result<(), String> {
        if let Some(sun) = self.sun {
            let parts = sun.color.to_array();
            let color = parts.iter().all(|part| (0.0..=20.0).contains(part)) && parts.iter().any(|part| *part > 0.1);
            // A moon behind thick clouds still gives some hundredths of a lux.
            if !(color && (0.0..=90.0).contains(&sun.elevation) && (0.01..=200_000.0).contains(&sun.lux)) {
                return Err(format!("this can't be a sun: {sun:?}"));
            }
        }
        (1e-3..=1e6).contains(&self.nits).then_some(()).ok_or_else(|| "brightness must be above 0".into())
    }

    /// With its files as full paths.
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut sky: Self = read(path)?;
        sky.check().map_err(|problem| format!("{}: {problem}", path.display()))?;
        for file in [&mut sky.background, &mut sky.reflections, &mut sky.diffuse] {
            *file = beside(path, file);
            if !file.is_file() {
                return Err(format!("{}: {} is missing", path.display(), file.display()));
            }
        }
        Ok(sky)
    }
}

/// `file` as a full path, if it is relative to the folder `of` is in.
pub fn beside(of: &Path, file: &Path) -> PathBuf {
    let path = of.parent().unwrap_or(Path::new("")).join(file);
    std::path::absolute(&path).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    #[test]
    fn every_look_in_the_repo_works() {
        let mut count = 0;
        for entry in std::fs::read_dir(assets().join("looks")).unwrap() {
            let path = entry.unwrap().path();
            let look = LookFile::load(&path).unwrap();
            for choice in &look.skies {
                crate::cinema::Cinema::load(&path, choice.light).unwrap();
            }
            count += 1;
        }
        assert!(count > 0);
    }

    #[test]
    fn broken_suns_are_refused() {
        let sky: SkyFile = read(&assets().join("skies/low_sun.sky.ron")).unwrap();
        let sun = sky.sun.unwrap();
        assert!(sky.check().is_ok());
        for broken in [
            ScannedSun { lux: f32::NAN, ..sun },
            ScannedSun { lux: -1.0, ..sun },
            ScannedSun { lux: f32::INFINITY, ..sun },
            ScannedSun { color: Vec3::ZERO, ..sun },
            ScannedSun { color: Vec3::new(1.0, f32::NAN, 1.0), ..sun },
            ScannedSun { color: Vec3::new(1.0, -0.1, 1.0), ..sun },
            ScannedSun { elevation: f32::NAN, ..sun },
        ] {
            assert!(SkyFile { sun: Some(broken), ..sky.clone() }.check().is_err(), "{broken:?}");
        }
        assert!(SkyFile { nits: f32::NAN, ..sky.clone() }.check().is_err());
    }

    #[test]
    fn mistakes_are_named() {
        let good = std::fs::read_to_string(assets().join("looks/sea.look.ron")).unwrap();
        let problem = |from: &str, to: &str| {
            assert!(good.contains(from), "the look no longer contains `{from}`");
            let look: Result<LookFile, _> = ron::from_str(&good.replacen(from, to, 1));
            look.map_err(|e| e.to_string()).and_then(|l| l.check()).unwrap_err()
        };
        assert!(problem("light: Noon", "light: Sunset").contains("two skies"));
        assert!(problem("visibility_km: 3)", "visibility_km: 3, clear_m: 3000)").contains("clear_m"));
        assert!(problem("tone:", "tune:").contains("tune"));
        assert!(problem("sharpness: ", "sharpness: 9").contains("sharpness"));
        assert!(problem("texture_samples: ", "texture_samples: 3").contains("texture_samples"));
    }
}
