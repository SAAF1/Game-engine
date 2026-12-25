//! Sun, sky, haze, exposure and picture quality. Works without a scenario too: insert a [`Look`]
//! and spawn a camera with [`SceneCamera`].

use crate::cinema::Cinema;
use crate::scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneSet};
use bevy::{
    anti_alias::smaa::{Smaa, SmaaPreset},
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfig, CascadeShadowConfigBuilder,
        DirectionalLightShadowMap, GeneratedEnvironmentMapLight, Skybox, atmosphere::ScatteringMedium,
        light_consts::lux,
    },
    pbr::{
        AtmosphereSettings, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion,
        ScreenSpaceAmbientOcclusionQualityLevel,
    },
    post_process::bloom::Bloom,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use eng_core::DVec3;
use eng_sim::Light;
use serde::{Deserialize, Serialize};

/// The Milestone 1 presets. Budgets are in the blueprint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    #[default]
    Medium,
}

impl Quality {
    /// The most triangles, draws and texture bytes a picture may use, shadows included.
    pub fn budget(self) -> (u64, u64, u64) {
        match self {
            Quality::Low => (400_000, 150, 384 << 20),
            Quality::Medium => (650_000, 200, 512 << 20),
        }
    }
}

/// What the light and picture quality should be. Read when a [`SceneCamera`] appears.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub light: Light,
    pub quality: Quality,
}

/// Effects to leave out, to see what they do or to draw faster. All are on unless named here.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Without {
    pub shadows: bool,
    pub occlusion: bool,
    pub smoothing: bool,
    pub glow: bool,
}

/// The sun and the air, which are made again when [`Look`] changes.
#[derive(Component)]
struct Weather;

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        // The sky lights everything, so there is no extra flat light.
        app.insert_resource(GlobalAmbientLight::NONE)
            .init_resource::<Without>()
            .add_systems(PreUpdate, (light_the_world, dress_cameras).run_if(plain))
            .add_systems(Update, (keep_sea_level, watch_for_close_ups.run_if(plain)).in_set(SceneSet::Draw));
    }
}

/// [`Cinema`] brings its own sky, sun and camera.
fn plain(look: Option<Res<Look>>, cinema: Option<Res<Cinema>>) -> bool {
    look.is_some() && cinema.is_none()
}

struct Sun {
    /// The way the light travels.
    direction: Vec3,
    lux: f32,
    /// Camera exposure. Higher is darker.
    ev100: f32,
}

fn sun(light: Light) -> Sun {
    // Clear skies use sunlight from outside the atmosphere: the sky dims and reddens it.
    let (direction, lux, ev100) = match light {
        Light::Noon => (Vec3::new(-0.4, -1.0, 0.3), lux::RAW_SUNLIGHT, 14.2),
        Light::Morning => (Vec3::new(-1.0, -0.35, 0.2), lux::RAW_SUNLIGHT, 13.4),
        Light::Sunset => (Vec3::new(1.0, -0.12, 0.2), lux::RAW_SUNLIGHT, 12.0),
        Light::Overcast => (Vec3::new(-0.2, -1.0, 0.1), 2_500.0, 11.2),
    };
    Sun { direction, lux, ev100 }
}

/// The way the sunlight travels. Not normalized.
pub(crate) fn sun_direction(light: Light) -> Vec3 {
    sun(light).direction
}

fn light_the_world(
    mut commands: Commands,
    look: Res<Look>,
    without: Res<Without>,
    old: Query<Entity, With<Weather>>,
    mut media: ResMut<Assets<ScatteringMedium>>,
) {
    if !look.is_changed() && !without.is_changed() {
        return;
    }
    old.iter().for_each(|entity| commands.entity(entity).despawn());
    let sun = sun(look.light);
    let size = if look.quality == Quality::Low { 1024 } else { 2048 };
    commands.insert_resource(DirectionalLightShadowMap { size });
    commands.spawn((
        Weather,
        // Also for the studio, where one object can be alone on layer 1.
        RenderLayers::from_layers(&[0, 1]),
        DirectionalLight {
            illuminance: sun.lux,
            shadow_maps_enabled: !without.shadows,
            // Bevy's 2 cm swallows the shadow of a nose. Don't lower the normal bias as well: at 0.8 a deck in
            // low sun gets stripes.
            shadow_depth_bias: 0.002,
            ..default()
        },
        shadow_maps(look.quality, false),
        Transform::default().looking_to(sun.direction, Vec3::Y),
    ));
    if look.light != Light::Overcast {
        // Beyond the drawn water the planet shows, so it is as dark as the sea.
        let air = Atmosphere {
            ground_albedo: Vec3::new(0.03, 0.05, 0.06),
            ..Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256)))
        };
        commands.spawn((Weather, Transform::from_xyz(0.0, -air.inner_radius, 0.0), air));
    }
}

/// How the shadow maps are spread over the distance. `close` spends the first one on the nearest 2 m, or it
/// would be too coarse for a face. That blurs shadows further away, so it is only for close-ups.
fn shadow_maps(quality: Quality, close: bool) -> CascadeShadowConfig {
    let (count, reach) = match quality {
        Quality::Low => (2, 150.0),
        Quality::Medium => (3, 250.0),
    };
    CascadeShadowConfigBuilder {
        num_cascades: count,
        // With only two, everything beyond the first would suffer too much.
        first_cascade_far_bound: if close && count > 2 { 2.0 } else { 20.0 },
        maximum_distance: reach,
        ..default()
    }
    .build()
}

fn watch_for_close_ups(
    look: Res<Look>,
    eye: Res<Eye>,
    frame: Res<CurrentFrame>,
    mut suns: Query<&mut CascadeShadowConfig, With<DirectionalLight>>,
    mut close: Local<bool>,
) {
    let nearest = frame.0.characters.iter().map(|c| distance_to_person(eye.position, c.value.position));
    let now = is_close(nearest.fold(f64::INFINITY, f64::min), *close);
    let changed = std::mem::replace(&mut *close, now) != now;
    for mut maps in &mut suns {
        // A new sun starts without knowing about a close-up.
        if changed || maps.is_added() {
            *maps = shadow_maps(look.quality, now);
        }
    }
}

/// From the line between a person's feet and the top of the head.
pub(crate) fn distance_to_person(eye: DVec3, feet: DVec3) -> f64 {
    let height = (eye.y - feet.y).clamp(0.0, 1.8);
    eye.distance(feet + DVec3::Y * height)
}

/// Starts at 1.5 m and ends at 2 m, so that it doesn't switch back and forth.
pub(crate) fn is_close(distance: f64, was: bool) -> bool {
    distance < if was { 2.0 } else { 1.5 }
}

/// How far below sea level the sky's planet starts, so that no wave trough is under ground.
const BELOW_SEA: f32 = 20.0;

fn keep_sea_level(origin: Res<Origin>, mut air: Query<(&Atmosphere, &mut Transform)>) {
    for (air, mut transform) in &mut air {
        transform.translation.y = -(air.inner_radius + BELOW_SEA + origin.0.y as f32);
    }
}

fn dress_cameras(
    mut commands: Commands,
    look: Res<Look>,
    without: Res<Without>,
    cameras: Query<Entity, Added<SceneCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        let (smaa, occlusion) = match look.quality {
            Quality::Low => (SmaaPreset::Medium, ScreenSpaceAmbientOcclusionQualityLevel::Low),
            Quality::Medium => (SmaaPreset::Ultra, ScreenSpaceAmbientOcclusionQualityLevel::High),
        };
        camera.insert((
            Hdr,
            Exposure { ev100: sun(look.light).ev100 },
            Tonemapping::TonyMcMapface,
            // Ambient occlusion can't be combined with multisampling.
            Msaa::Off,
        ));
        if !without.smoothing {
            camera.insert(Smaa { preset: smaa });
        }
        if !without.occlusion {
            camera.insert(ScreenSpaceAmbientOcclusion { quality_level: occlusion, ..default() });
        }
        if look.quality == Quality::Medium && !without.glow {
            camera.insert(Bloom::NATURAL);
        }
        if look.light == Light::Overcast {
            let sky = images.add(cloudy_sky());
            let horizon = cloud_brightness(0.0) * CLOUD_NITS;
            camera.insert((
                Skybox { image: Some(sky.clone()), brightness: CLOUD_NITS, ..default() },
                GeneratedEnvironmentMapLight { environment_map: sky, intensity: CLOUD_NITS, ..default() },
                DistanceFog {
                    color: Color::LinearRgba(
                        CLOUD_TINT * horizon * Exposure { ev100: sun(look.light).ev100 }.exposure(),
                    ),
                    falloff: FogFalloff::from_visibility(6_000.0),
                    ..default()
                },
            ));
        } else {
            camera.insert((AtmosphereSettings::default(), AtmosphereEnvironmentMapLight::default()));
        }
    }
}

/// Brightness of thick cloud straight up, in cd/m².
const CLOUD_NITS: f32 = 3_000.0;
const CLOUD_TINT: LinearRgba = LinearRgba::rgb(0.88, 0.95, 1.0);

/// The standard overcast sky (CIE): three times brighter above than at the horizon. Below it, the dim sea.
fn cloud_brightness(up: f32) -> f32 {
    if up >= 0.0 { (1.0 + 2.0 * up) / 3.0 } else { 0.33 * (1.0 + up * 4.0).max(0.12) }
}

fn cloudy_sky() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let side = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let up = match face {
                    2 => 1.0,
                    3 => -1.0,
                    _ => -side(y),
                };
                let flat = match face {
                    2 | 3 => Vec2::new(side(x), side(y)),
                    _ => Vec2::new(side(x), 1.0),
                };
                let light = cloud_brightness(up / Vec3::new(flat.x, up, flat.y).length());
                for part in [CLOUD_TINT.red * light, CLOUD_TINT.green * light, CLOUD_TINT.blue * light, 1.0] {
                    data.extend(half(part).to_le_bytes());
                }
            }
        }
    }
    let size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 6 };
    let mut image =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

/// A number from 2^-14 to 1 as a 16-bit float.
fn half(value: f32) -> u16 {
    let bits = value.clamp(6.2e-5, 1.0).to_bits();
    (((bits >> 23) - 112) << 10 | (bits >> 13 & 0x3ff)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_close_up_starts_and_ends_at_different_distances() {
        let feet = DVec3::new(10.0, 4.0, 0.0);
        let face = distance_to_person(DVec3::new(10.0, 5.7, 1.0), feet);
        assert!((face - 1.0).abs() < 1e-9, "at eye height only the horizontal distance counts: {face}");
        assert!((distance_to_person(DVec3::new(10.0, 6.8, 0.0), feet) - 1.0).abs() < 1e-9);
        assert_eq!([1.4, 1.7, 2.1].map(|d| is_close(d, false)), [true, false, false]);
        assert_eq!([1.4, 1.7, 2.1].map(|d| is_close(d, true)), [true, true, false]);
        assert!(!is_close(f64::INFINITY, true), "nobody there");
    }

    #[test]
    fn half_floats() {
        assert_eq!((half(1.0), half(0.5), half(0.75)), (0x3c00, 0x3800, 0x3a00));
    }
}
