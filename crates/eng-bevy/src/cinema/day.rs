//! Any hour from a day of cooked skies, see `tools/sky-cooker/src/day.rs`. The pictures of the two nearest heights of the
//! sun are mixed. What has a sharp shape is drawn into the mix where it stands at that moment, see `mixed_sky.rs`.

use super::{
    daylight::Daylight,
    file::SkyChoice,
    mixed_sky::{Mixing, SkyTerms},
    turn_to_sun,
};
use bevy::prelude::*;
use eng_env::SunPath;
use eng_sim::Light;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// `*.day.ron`, written by `tools/sky-cooker`. The sun is straight ahead, at -z.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayFile {
    /// By rising heights of the sun.
    hours: Vec<Hour>,
    /// Outside the air.
    sun_lux: f32,
    moon_lux: Vec3,
    /// What the air leaves of either at a height in degrees.
    left: Vec<(f32, Vec3)>,
    #[serde(skip)]
    folder: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hour {
    /// Degrees of the sun above the horizon.
    height: f32,
    /// Of the sky alone, on flat ground.
    lux: f32,
    /// cd/m² for a 1 in the pictures.
    nits: f32,
    /// The moon shines, and the glow kept apart is hers.
    moonlit: bool,
    /// How the names of its pictures start.
    files: String,
}

/// The pictures of one hour, in the order in which [`super::mixed_sky`] wants them.
pub(super) const PICTURES: [&str; 4] = ["background", "glow", "reflections", "diffuse"];
/// Square degrees that a sun or a full moon covers, as a solid angle.
const DISC: f32 = 6.8e-5;
/// A sun drawn with all its light would shine through every filter. This is so many times what the sky gives on average.
const MOST_SUN: f32 = 400.0;
/// cd/m² of a full moon that lights the ground with 1 lux, as pale as she looks to an eye that got used to the dark.
const MOON_DISC: f32 = 0.8;
/// cd/m² of a star of middling brightness, as eyes and films show them.
const STARS: f32 = 0.037;

impl DayFile {
    pub fn load(path: &Path) -> Result<Self, String> {
        let wrong = |problem: &str| format!("{}: {problem}", path.display());
        let text = std::fs::read_to_string(path).map_err(|e| wrong(&e.to_string()))?;
        let mut day: Self = ron::from_str(&text).map_err(|e| wrong(&e.to_string()))?;
        if day.hours.len() < 2 || !day.hours.is_sorted_by(|a, b| a.height < b.height) {
            return Err(wrong("it needs at least two heights of the sun, the lowest first"));
        }
        if day.hours.iter().any(|hour| hour.nits <= 0.0 || hour.lux <= 0.0) {
            return Err(wrong("no sky is quite black"));
        }
        if day.left.is_empty() || !day.left.is_sorted_by(|a, b| a.0 < b.0) {
            return Err(wrong("what the air leaves has to be sorted by height"));
        }
        let name = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(ENDING));
        day.folder = path.with_file_name(name.ok_or_else(|| wrong("its name has to end in .day.ron"))?);
        Ok(day)
    }

    /// How much shows through the clouds.
    pub fn through(&self) -> PathBuf {
        self.folder.join("through.ktx2")
    }

    pub fn hours(&self) -> usize {
        self.hours.len()
    }

    pub fn picture(&self, hour: usize, which: &str) -> PathBuf {
        self.folder.join(format!("{}.{which}.ktx2", self.hours[hour].files))
    }

    /// What shines at a time, which two hours to mix, and what to draw into them.
    pub(super) fn at(&self, path: &SunPath, time: f64, choice: &SkyChoice) -> (Daylight, Mixing) {
        let turn = Quat::from_rotation_y(choice.turn.to_radians());
        let sun = turn * path.towards(time).as_vec3();
        let rotation = turn * turn_to_sun(-path.sky_towards(time).as_vec3());
        let height = sun.y.clamp(-1.0, 1.0).asin().to_degrees();
        let last = self.hours.len() - 2;
        let first = self.hours.iter().rposition(|hour| hour.height <= height).unwrap_or(0).min(last);
        let (a, b) = (&self.hours[first], &self.hours[first + 1]);
        let part = ((height - a.height) / (b.height - a.height)).clamp(0.0, 1.0);
        // Light falls by the same factor for each degree, more or less.
        let between = |a: f32, b: f32| (a.ln() + (b.ln() - a.ln()) * part).exp();
        let nits = between(a.nits, b.nits);

        let (sunlight, moonlight) = (self.left(height) * self.sun_lux, self.left(-height) * self.moon_lux);
        // There is one light for both. The moon's may only come once the sun's has gone, and by then the sky is dark.
        let (way, light) = if sunlight.max_element() > 0.0 {
            (sun, sunlight)
        } else {
            (-sun, moonlight * smoothstep(-5.0, -10.0, height))
        };
        // A low sun hardly lights the ground, but whatever stands on it.
        let around = between(a.lux, b.lux) + luminance(light) * way.y.max(0.3);
        let burns = match height {
            ..-4.0 => Light::Night,
            20.0.. => Light::Noon,
            _ if path.hour_at(time) < 12.0 => Light::Morning,
            _ => Light::Sunset,
        };
        let daylight = Daylight {
            light: burns,
            goes: -way,
            sun: Some(light),
            rotation,
            nits,
            ev100: fitting(around) + choice.ev100,
            night: smoothstep(-1.0, -9.0, height),
            mixed: Some((first, part)),
        };
        let pole = turn * path.pole().as_vec3();
        let stars = Quat::from_axis_angle(pole, (path.hour_at(time) / 24.0 * std::f64::consts::TAU) as f32) * rotation;
        let strongest = |light: Vec3, nits_of_disc: f32| {
            let much = luminance(light);
            if much > 0.0 { light / much * (nits_of_disc / nits).min(MOST_SUN) } else { Vec3::ZERO }
        };
        let terms = SkyTerms {
            sun: rotation.inverse() * sun,
            part,
            sun_disc: strongest(sunlight, luminance(sunlight) / DISC),
            first_moonlit: a.moonlit.into(),
            // By dusk she is pale, but never gone.
            moon_disc: strongest(moonlight, (luminance(moonlight) * MOON_DISC).max(0.6 * nits)),
            second_moonlit: b.moonlit.into(),
            to_stars: Vec4::from(stars),
            stars: STARS / nits,
        };
        (daylight, Mixing { first, terms })
    }

    fn left(&self, height: f32) -> Vec3 {
        let next = self.left.partition_point(|(at, _)| *at <= height);
        match (next.checked_sub(1).map(|i| self.left[i]), self.left.get(next)) {
            (None, _) => Vec3::ZERO,
            (Some((_, left)), None) => left,
            (Some((from, a)), Some((to, b))) => a.lerp(*b, (height - from) / (to - from)),
        }
    }
}

/// How the name of a day of skies ends.
pub(super) const ENDING: &str = ".day.ron";

/// Lux around an eye, and the exposure that suits it: those of our looks for a full moon, an evening, a morning and noon.
/// The dark is made up for, but not all of it.
const FITTING: [(f32, f32); 4] = [(0.37, -1.4), (11_600.0, 11.7), (30_500.0, 13.0), (113_000.0, 13.5)];

fn fitting(lux: f32) -> f32 {
    let next = FITTING.partition_point(|(known, _)| *known <= lux).clamp(1, FITTING.len() - 1);
    let ((from, a), (to, b)) = (FITTING[next - 1], FITTING[next]);
    a + (b - a) * (lux / from).log2() / (to / from).log2()
}

/// Where the sun stands in a light, for a scene without a clock: at midsummer in the south of France.
pub(super) fn usual(light: Light) -> SunPath {
    let hour = match light {
        Light::Morning => 6.5,
        Light::Noon | Light::Overcast => 12.5,
        Light::Sunset => 18.9,
        Light::Night => 0.0,
    };
    SunPath { hour, latitude: 43.0, day_of_year: 172.0, hours_per_minute: 0.0 }
}

fn luminance(light: Vec3) -> f32 {
    light.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

fn smoothstep(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cinema::{Cinema, Scan};

    fn look() -> (SkyChoice, std::sync::Arc<DayFile>) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/looks/day.look.ron");
        let Cinema { choice, sky: Scan::Day(file), .. } = Cinema::load(&path, Light::Sunset).unwrap() else {
            panic!("a whole day")
        };
        (choice, file)
    }

    #[test]
    fn has_all_its_pictures() {
        let (_, day) = look();
        for hour in 0..day.hours() {
            for which in PICTURES.iter().chain(&["small"]) {
                assert!(day.picture(hour, which).is_file(), "{which} of {hour}");
            }
        }
        assert!(day.through().is_file());
    }

    /// From one second to the third: neither the light, nor the sky, nor what an eye opens to may jump.
    /// The sun and the moon take turns while neither is up.
    #[test]
    fn goes_by_without_a_jump() {
        let (choice, day) = look();
        for latitude in [-35.0, 0.0, 43.0, 66.0] {
            let path = SunPath { hour: 0.0, latitude, day_of_year: 172.0, hours_per_minute: 60.0 };
            let sky =
                |now: &Daylight, mixing: &Mixing| (now.nits.log2(), now.ev100, mixing.first as f32 + mixing.terms.part);
            let mut before = day.at(&path, 0.0, &choice);
            for step in 1..=24 * 1800 {
                let time = step as f64 / 1800.0;
                let now = day.at(&path, time, &choice);
                let ((a, b, c), (x, y, z)) = (sky(&before.0, &before.1), sky(&now.0, &now.1));
                let at = format!("at {:.2} h, {latitude} degrees north", path.hour_at(time));
                assert!(
                    (a - x).abs() < 0.05 && (b - y).abs() < 0.05 && (c - z).abs() < 0.02,
                    "{at}: {before:?} {now:?}"
                );
                let light = |now: &Daylight| now.sun.unwrap().max_element() * (-now.ev100).exp2();
                let (was, is) = (light(&before.0), light(&now.0));
                assert!((was - is).abs() < 0.4, "{at}: {was} {is}");
                let turned = before.0.goes.dot(now.0.goes) < 0.99;
                assert!(!turned || was.min(is) == 0.0, "{at}: the light turned while it was there");
                before = now;
            }
        }
    }

    #[test]
    fn shows_a_cooked_hour_as_it_is() {
        let (choice, day) = look();
        let path = SunPath { hour: 12.0, latitude: 0.0, day_of_year: 80.0, hours_per_minute: 0.0 };
        let (now, Mixing { first, terms }) = day.at(&path, 0.0, &choice);
        assert_eq!((first, terms.part), (day.hours() - 2, 1.0), "{now:?}");
        assert!((now.nits / day.hours[first + 1].nits - 1.0).abs() < 1e-4);
        assert!((now.ev100 - 13.5).abs() < 0.3 && now.night == 0.0, "{now:?}");
    }
}
