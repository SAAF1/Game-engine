//! What shines on the world at this moment, whether its sky was scanned at one hour or is mixed for any. Everything that
//! cares about the light asks here.

use super::{Cinema, Gleam, Graded, Haze, Rainy, Scan, ScannedLight, color, day, light_direction, turn_to_sun};
use crate::{
    look::{Look, Without},
    scene::{CurrentFrame, SceneData},
    smoke::Smoky,
};
use bevy::{
    camera::Exposure,
    light::{EnvironmentMapLight, Skybox},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::ColorGrading,
};
use eng_env::SunPath;
use eng_sim::Light;
use std::f32::consts::PI;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Daylight {
    /// Which lamps burn. In a day that goes by it changes with the height of the sun.
    pub light: Light,
    /// Where the light of the sun goes, or of the moon.
    pub goes: Vec3,
    /// Lux by color. `None` if clouds hide it all day, and `ZERO` while neither is up.
    pub sun: Option<Vec3>,
    /// Turns the pictures of the sky, whose sun is at -z.
    pub rotation: Quat,
    /// cd/m² for a 1 in the pictures of the sky.
    pub nits: f32,
    /// What suits the light in the open. Eyes open further indoors.
    pub ev100: f32,
    /// How dark it has become in a day that goes by, from 0 to 1. A sky of a single hour is always at 0.
    pub night: f32,
    /// Which skies of a day it is mixed from: the number of the first, and how much of the next.
    pub(super) mixed: Option<(usize, f32)>,
}

impl Daylight {
    pub(super) fn still(cinema: &Cinema, light: Light) -> Option<Self> {
        let Scan::Still(sky) = &cinema.sky else { return None };
        let goes = light_direction(light, &cinema.choice);
        let rotation = match sky.sun {
            Some(_) => turn_to_sun(goes),
            None => Quat::from_rotation_y(cinema.choice.turn.to_radians()),
        };
        let sun = sky.sun.map(|sun| sun.color * sun.lux);
        Some(Self { light, goes, sun, rotation, nits: sky.nits, ev100: cinema.choice.ev100, night: 0.0, mixed: None })
    }

    /// The way to the sun or the moon.
    pub fn from(&self) -> Vec3 {
        -self.goes.normalize()
    }

    /// Where sunlight goes and how strong it is, for what gets no light from clouds.
    pub(super) fn sunlight(&self) -> (Vec3, Vec3) {
        self.sun.map_or((Vec3::NEG_Y, Vec3::ZERO), |sun| (self.goes, sun))
    }

    /// What haze sends on of it.
    pub(super) fn haze_glow(&self, share: f32) -> Vec3 {
        self.sun.unwrap_or_default() * share / (4.0 * PI)
    }

    /// Whether rooms look different in it than in `other`.
    pub(crate) fn differs(&self, other: &Self) -> bool {
        let much = |a: f32, b: f32| (a - b).abs() > 0.03 * a.max(b);
        let turned = self.from().dot(other.from()) < 1f32.to_radians().cos();
        let (a, b) = (self.sun.unwrap_or_default(), other.sun.unwrap_or_default());
        self.light != other.light || much(self.nits, other.nits) || turned || much(a.element_sum(), b.element_sum())
    }
}

/// The time of day, for a program that sets it itself: to sleep until morning, or to hold an evening. Without it the
/// scenario's own counts. Only a look with a day of skies can show it.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Clock(pub SunPath);

fn path(data: Option<&SceneData>, look: &Look) -> SunPath {
    match data.and_then(|data| data.scenario.day.map(|day| (day, data.scenario.light))) {
        // Someone asked for another light than the scenario's.
        Some((_, light)) if light != look.light => day::usual(look.light),
        Some((day, _)) => SunPath {
            hour: day.hour,
            latitude: day.latitude,
            day_of_year: day.day_of_year,
            hours_per_minute: day.hours_per_minute,
        },
        None => day::usual(look.light),
    }
}

/// What time it is, and with it the light and the sky.
pub(super) fn tell(
    (cinema, look): (Res<Cinema>, Res<Look>),
    (data, clock): (Option<Res<SceneData>>, Option<Res<Clock>>),
    frame: Option<Res<CurrentFrame>>,
    before: Option<ResMut<Daylight>>,
    mut commands: Commands,
) {
    let now = match &cinema.sky {
        Scan::Still(_) => Daylight::still(&cinema, look.light),
        Scan::Day(file) => {
            let path = clock.map_or_else(|| path(data.as_deref(), &look), |clock| clock.0);
            let time = frame.map_or(0.0, |frame| frame.0.time);
            let (now, mixing) = file.at(&path, time, &cinema.choice);
            commands.insert_resource(mixing);
            Some(now)
        }
    };
    match (before, now) {
        (Some(mut before), Some(now)) => _ = before.set_if_neq(now),
        (None, Some(now)) => commands.insert_resource(now),
        _ => {}
    }
}

/// Strength belongs in `illuminance`, and a color above 1 would be cut off by some tools.
pub(super) fn shine(light: Vec3) -> (f32, Color) {
    let most = light.max_element();
    if most <= 0.0 {
        return (0.0, Color::WHITE);
    }
    (most, Color::linear_rgb(light.x / most, light.y / most, light.z / most))
}

type OnCamera = (
    &'static mut Exposure,
    &'static mut Skybox,
    Option<&'static mut EnvironmentMapLight>,
    Option<&'static mut Haze>,
    Option<&'static mut Rainy>,
    Option<&'static mut Smoky>,
    Option<&'static mut Gleam>,
);

/// Hands the light of this moment to everything that was dressed in another one.
pub(super) fn follow(
    (cinema, now, without): (Res<Cinema>, Res<Daylight>, Res<Without>),
    mut suns: Query<(&mut Transform, &mut DirectionalLight), With<ScannedLight>>,
    mut cameras: Query<OnCamera>,
    mut films: Query<(&mut ColorGrading, Option<&mut Bloom>), With<Graded>>,
) {
    if !now.is_changed() {
        return;
    }
    let (sunlight, sun) = now.sunlight();
    if let Some(sun) = now.sun {
        for (mut place, mut light) in &mut suns {
            *place = Transform::default().looking_to(now.goes, Vec3::Z);
            (light.illuminance, light.color) = shine(sun);
            light.shadow_maps_enabled = !without.shadows && light.illuminance > 0.0;
        }
    }
    let grade = cinema.grade(now.night);
    for (mut colors, glare) in &mut films {
        colors.set_if_neq(color(&grade));
        if let Some(mut glare) = glare {
            glare.intensity = grade.glare;
        }
    }
    let Daylight { rotation, nits, .. } = *now;
    for (mut exposure, mut background, lights, haze, rain, smoke, gleam) in &mut cameras {
        exposure.ev100 = now.ev100;
        (background.rotation, background.brightness) = (rotation, nits);
        if let Some(mut sky) = lights {
            (sky.rotation, sky.intensity) = (rotation, nits);
        }
        if let Some(mut haze) = haze {
            (haze.rotation, haze.nits, haze.sun) = (rotation, nits, now.from());
            (haze.glow, haze.drifts) = (now.haze_glow(cinema.choice.haze_glow), 1.0 - now.night);
        }
        if let Some(mut rain) = rain {
            (rain.rotation, rain.nits, rain.sunlight, rain.sun) = (rotation, nits, sunlight, sun);
        }
        if let Some(mut smoke) = smoke {
            (smoke.rotation, smoke.nits, smoke.sunlight, smoke.sun) = (rotation, nits, sunlight, sun);
        }
        if let Some(mut gleam) = gleam {
            (gleam.rotation, gleam.nits, gleam.sunlight, gleam.sun) = (rotation, nits, sunlight, sun);
        }
    }
}
