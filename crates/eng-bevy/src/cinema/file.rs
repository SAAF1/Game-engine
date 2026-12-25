//! The text files a look is made of, and what makes them wrong.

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
    /// A `*.sky.ron` from `tools/sky-cooker`, relative to the look file.
    pub sky: PathBuf,
    /// Camera exposure. Higher is darker, by half for each step.
    pub ev100: f32,
    /// Lux of soft light from straight above that casts shadows, for skies without a sun. The sky itself is
    /// stopped by nothing yet, so without this the inside of a ship is as bright as its deck.
    #[serde(default)]
    pub overhead_lux: f32,
    /// Kilometres after which only 5% of the contrast is left. The rest is the color of the sky at the horizon.
    pub visibility_km: f32,
    /// Degrees to turn a sky without a sun by, to the left. One with a sun is turned to where our sun is.
    #[serde(default)]
    pub turn: f32,
    /// In place of the film's own.
    pub grade: Option<Grade>,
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
    /// Above 0 is warmer.
    pub warmth: f32,
    /// Share of the light that spreads in the lens. A wide bright sky lifts all blacks with it.
    pub glare: f32,
}

impl Grade {
    fn check(&self) -> Result<(), String> {
        within("contrast", self.contrast, 0.5, 2.0)?;
        within("saturation", self.saturation, 0.0, 2.0)?;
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
    /// How many samples a texture seen at a flat angle may take: 1, 2, 4, 8 or 16.
    pub texture_samples: u16,
    pub glare: bool,
    /// Grain, dark edges and sharpness. They share one pass.
    pub finish: bool,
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
            choice.grade.map_or(Ok(()), |grade| grade.check())?;
            within("turn", choice.turn, -360.0, 360.0)?;
            within("ev100", choice.ev100, 0.0, 20.0)?;
            within("visibility_km", choice.visibility_km, 0.1, 500.0)?;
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
            if !(first > 0.5 && reach > first && reach <= 2000.0) {
                return wrong("shadows.first must be above 0.5 and below shadows.reach, which may be 2000 at most");
            }
        }
        Ok(())
    }
}

impl SkyFile {
    /// With its files as full paths.
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut sky: Self = read(path)?;
        if !(sky.nits.is_finite() && sky.nits > 0.0) {
            return Err(format!("{}: brightness must be above 0", path.display()));
        }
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
    fn mistakes_are_named() {
        let good = std::fs::read_to_string(assets().join("looks/sea.look.ron")).unwrap();
        let problem = |from: &str, to: &str| {
            assert!(good.contains(from), "the look no longer contains `{from}`");
            let look: Result<LookFile, _> = ron::from_str(&good.replacen(from, to, 1));
            look.map_err(|e| e.to_string()).and_then(|l| l.check()).unwrap_err()
        };
        assert!(problem("light: Noon", "light: Sunset").contains("two skies"));
        assert!(problem("tone:", "tune:").contains("tune"));
        assert!(problem("sharpness: ", "sharpness: 9").contains("sharpness"));
        assert!(problem("texture_samples: ", "texture_samples: 3").contains("texture_samples"));
    }
}
