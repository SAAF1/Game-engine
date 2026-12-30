//! Shadows of clouds that drift over everything the sun lights. `eng-env` says where they are, and `clouds.wesl` is its
//! card side. No material has a free slot for a picture of them, so they are worked out at each dot, from three numbers.

use super::{Cinema, Daylight, Scan, ScannedLight};
use crate::{
    look::Without,
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet},
};
use bevy::{light::SunDisk, prelude::*, shader::load_shader_library};
use eng_core::DVec2;
use eng_env::Clouds;

/// How far the clouds are shifted along x and z, seen from Bevy's (0, 0, 0), and how thick air has to be to count as one.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CloudsNow(pub Vec3);

/// Nothing is ever this thick.
const NONE: f32 = 2.0;
/// How finely the shade at the eye is told, as in `shadows.wesl`.
const SHADE_STEPS: f64 = 200.0;
/// High up the wind is about this much faster than at 10 m, see `eng-env`.
pub(super) const FASTER: f64 = 1.5;

/// The wind near the ground along x and z, metres per second. Clouds and mist go with it. Dust in the beams drifts at its own slow pace, as the air between decks does.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Breeze(pub DVec2);

/// For land, which has no wind of its own yet.
impl Default for Breeze {
    fn default() -> Self {
        Self(DVec2::new(6.0, 2.0))
    }
}

impl Default for CloudsNow {
    fn default() -> Self {
        Self(Vec3::new(0.0, 0.0, NONE))
    }
}

/// Also for those that may come without the look, such as smoke.
pub(super) fn load(app: &mut App) {
    load_shader_library!(app, "clouds.wesl");
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<CloudsNow>()
        .init_resource::<Breeze>()
        .add_systems(Update, drift_clouds.in_set(SceneSet::Draw).run_if(resource_exists::<Cinema>));
}

pub(super) fn drift_clouds(
    (cinema, daylight, without): (Res<Cinema>, Res<Daylight>, Res<Without>),
    (frame, origin): (Option<Res<CurrentFrame>>, Option<Res<Origin>>),
    data: Option<Res<SceneData>>,
    (mut now, mut breeze): (ResMut<CloudsNow>, ResMut<Breeze>),
    eyes: Query<&GlobalTransform, With<SceneCamera>>,
    mut suns: Query<(Entity, &mut DirectionalLight, Option<&mut SunDisk>), With<ScannedLight>>,
    mut commands: Commands,
) {
    let wind = data.as_ref().and_then(|data| data.sea.as_ref()?.wind.as_ref());
    let wind = wind.map_or(Breeze::default(), |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        Breeze(DVec2::new(sin, -cos) * wind.wind_speed_10m)
    });
    breeze.set_if_neq(wind);
    let time = frame.map_or(0.0, |frame| frame.0.time);
    let towards = daylight.from().as_dvec3();
    // Shadows race over the ground while a sun rises that goes faster than ours, and would only flicker.
    let seen = if matches!(cinema.sky, Scan::Day(_)) { (towards.y / 0.15).clamp(0.0, 1.0) } else { 1.0 };
    let clouds = Clouds {
        cover: f64::from(cinema.choice.clouds) * seen,
        height: cinema.choice.cloud_height.into(),
        drift: wind.0 * FASTER * time,
    };
    let thinnest = clouds.thinnest().filter(|_| daylight.sun.is_some() && !without.cloud_shadows);
    let origin = origin.map_or(default(), |origin| origin.0);
    let shift = clouds.shift(towards, origin).as_vec2();
    let eye = eyes.iter().next().map_or(default(), |eye| eye.translation().as_dvec3()) + origin;
    // Two numbers in one: steps of two for the shade at the eye, and what is left is how thick a cloud is.
    let packed = thinnest.map(|thinnest| 2.0 * (clouds.light(eye, towards) * SHADE_STEPS).round() + thinnest);
    now.set_if_neq(CloudsNow(shift.extend(thinnest.map_or(NONE, |thinnest| thinnest as f32))));
    for (sun, mut light, disk) in &mut suns {
        // Read back by `cloud_shade` in `shadows.wesl`. Nothing else looks at these: the sun's disk belongs to an atmosphere,
        // which no scanned sky has.
        let color = light.color.with_alpha(packed.map_or(1.0, |packed| -packed as f32));
        if light.color != color {
            light.color = color;
        }
        let wanted = SunDisk { angular_size: shift.x, intensity: shift.y };
        match disk {
            Some(mut disk) => *disk = wanted,
            None => _ = commands.entity(sun).insert(wanted),
        }
    }
}
