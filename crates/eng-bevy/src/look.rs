//! Sun, sky, haze, exposure and picture quality. Works without a scenario too: insert a [`Look`]
//! and spawn a camera with [`SceneCamera`].

use crate::cinema::Cinema;
use crate::scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneSet};
use crate::water::WaterChecks;
use bevy::{
    anti_alias::smaa::{Smaa, SmaaPreset},
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    gltf::DefaultGltfImageSampler,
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
    /// Samples taken along a slanted texture. Decks, beaches and walls are mostly seen at a slant, where one alone smears.
    fn slanted_samples(self) -> u16 {
        match self {
            Self::Low => 4,
            Self::Medium => 8,
        }
    }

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
    /// The light that comes from the whole sky, which is worked out again for every picture. A clear sky stays visible.
    pub sky_light: bool,
    pub haze: bool,
    /// All that falls and drips.
    pub rain: bool,
    /// The grey of far rain and its folds.
    pub rain_veil: bool,
    /// Drops in the air, and where they splash.
    pub rain_drops: bool,
    /// Rings on the sea and on wet things.
    pub rain_rings: bool,
    /// What wet things mirror of the scene.
    pub wet_mirror: bool,
    /// Saving rays in that mirror: without this, each pixel looks three ways in every picture and not only in single ones.
    pub one_mirror_ray: bool,
    /// Leaving corner shading out where only sea or sky is, which don't show it.
    pub dry_corners: bool,
    /// Leaving haze out where there is too little of it to see.
    pub sparing_haze: bool,
    /// Sunbeams in the air near the camera.
    pub beams: bool,
    /// Banks of fog.
    pub fog: bool,
    /// What clouds take from the sun as they pass.
    pub cloud_shadows: bool,
    /// The sky's drift with the wind.
    pub moving_sky: bool,
    /// The light of a scene's lamps and their shadows. Rooms keep what bounces.
    pub lamps: bool,
    /// Sharpness, dark corners and grain.
    pub finish: bool,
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
            .add_systems(PreStartup, sharpen.run_if(plain))
            .add_systems(PreUpdate, (light_the_world, dress_cameras).run_if(plain))
            .add_systems(Update, (keep_sea_level, watch_for_close_ups.run_if(plain)).in_set(SceneSet::Draw));
    }
}

/// [`Cinema`] brings its own sky, sun, camera and texture filtering.
fn plain(look: Option<Res<Look>>, cinema: Option<Res<Cinema>>) -> bool {
    look.is_some() && cinema.is_none()
}

/// Before any model loads, because a texture keeps the sampler it was loaded with.
fn sharpen(look: Res<Look>, sampler: Res<DefaultGltfImageSampler>) {
    let mut slanted = sampler.get();
    slanted.set_anisotropic_filter(look.quality.slanted_samples());
    sampler.set(&slanted);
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
        // The moon. From the side of the sunset, so that views made for one suit the other.
        Light::Night => (Vec3::new(1.0, -0.36, 0.2), 1.0, -0.3),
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
    water: Option<Res<WaterChecks>>,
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
        shadow_maps(look.quality, f64::INFINITY),
        Transform::default().looking_to(sun.direction, Vec3::Y),
    ));
    if look.light != Light::Overcast {
        // Beyond the drawn water or land the planet shows, so it is as dark as the sea or as grass.
        let land = water.is_none();
        let air = Atmosphere {
            ground_albedo: if land { Vec3::new(0.10, 0.12, 0.05) } else { Vec3::new(0.03, 0.05, 0.06) },
            ..Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256)))
        };
        commands.spawn((Weather, Transform::from_xyz(0.0, -air.inner_radius, 0.0), air));
    }
}

/// How the shadow maps are spread over the distance, while the nearest person is `distance` metres away.
fn shadow_maps(quality: Quality, distance: f64) -> CascadeShadowConfig {
    let (count, reach) = match quality {
        Quality::Low => (2, 150.0),
        Quality::Medium => (3, 250.0),
    };
    let mut maps = CascadeShadowConfigBuilder {
        num_cascades: count,
        first_cascade_far_bound: 20.0,
        maximum_distance: reach,
        ..default()
    }
    .build();
    if let Some(reach) = close_up(distance).filter(|_| quality == Quality::Medium) {
        maps.bounds.insert(0, reach);
    }
    maps
}

/// Near a person one more shadow map covers the nearest metres, because the others are too coarse for a face. They
/// stay as they are, so no shadow further away changes. Only the distance counts, not what was drawn before: the
/// same view must always look the same.
pub(crate) fn close_up(distance: f64) -> Option<f32> {
    // It grows from almost nothing, so nobody sees it arrive.
    (distance < 3.0).then(|| 0.3 + 1.7 * ((3.0 - distance) / 1.5).min(1.0) as f32)
}

fn watch_for_close_ups(
    look: Res<Look>,
    eye: Res<Eye>,
    frame: Res<CurrentFrame>,
    mut suns: Query<&mut CascadeShadowConfig, With<DirectionalLight>>,
) {
    let nearest = frame.0.characters.iter().map(|c| distance_to_person(eye.position, c.value.position));
    let wanted = shadow_maps(look.quality, nearest.fold(f64::INFINITY, f64::min));
    for mut maps in &mut suns {
        if maps.bounds != wanted.bounds {
            *maps = wanted.clone();
        }
    }
}

/// From the line between a person's feet and the top of the head.
pub(crate) fn distance_to_person(eye: DVec3, feet: DVec3) -> f64 {
    let height = (eye.y - feet.y).clamp(0.0, 1.8);
    eye.distance(feet + DVec3::Y * height)
}

/// How far below height 0 the sky's planet starts, so that no wave trough and no valley is under ground. A valley
/// deeper than that would show the planet instead of its own ground. Without the water plugin a scene is on land.
const BELOW_SEA: f32 = 20.0;
const BELOW_LAND: f32 = 200.0;

fn keep_sea_level(origin: Res<Origin>, water: Option<Res<WaterChecks>>, mut air: Query<(&Atmosphere, &mut Transform)>) {
    let below = if water.is_none() { BELOW_LAND } else { BELOW_SEA };
    for (air, mut transform) in &mut air {
        transform.translation.y = -(air.inner_radius + below + origin.0.y as f32);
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
            camera.insert(AtmosphereSettings::default());
            if !without.sky_light {
                camera.insert(AtmosphereEnvironmentMapLight::default());
            }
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
    use bevy::ecs::system::RunSystemOnce;
    use eng_core::Pose;
    use eng_sim::{Frame, Named};

    #[test]
    fn a_close_up_adds_a_shadow_map_and_changes_no_other() {
        let feet = DVec3::new(10.0, 4.0, 0.0);
        let face = distance_to_person(DVec3::new(10.0, 5.7, 1.0), feet);
        assert!((face - 1.0).abs() < 1e-9, "at eye height only the horizontal distance counts: {face}");
        assert!((distance_to_person(DVec3::new(10.0, 6.8, 0.0), feet) - 1.0).abs() < 1e-9);
        assert_eq!([0.5, 1.5, 3.0, f64::INFINITY].map(close_up), [Some(2.0), Some(2.0), None, None]);
        let (near, far) = (shadow_maps(Quality::Medium, 1.0), shadow_maps(Quality::Medium, 9.0));
        assert_eq!(near.bounds[1..], far.bounds, "shadows further away must not change");
        assert_eq!(shadow_maps(Quality::Low, 1.0).bounds.len(), 2);
    }

    #[test]
    fn shadows_dont_depend_on_the_view_before() {
        let mut world = World::new();
        world.insert_resource(Look::default());
        let feet = DVec3::new(10.0, 4.0, 0.0);
        let person = Named { name: "sailor".into(), value: Pose { position: feet, ..Pose::IDENTITY } };
        world.insert_resource(CurrentFrame(Frame { characters: vec![person], ..Default::default() }));
        let mut bounds_after = |distances: &[f64]| {
            let sun = world.spawn((DirectionalLight::default(), shadow_maps(Quality::Medium, f64::INFINITY))).id();
            for distance in distances {
                world.insert_resource(Eye { position: feet + DVec3::new(*distance, 1.7, 0.0), ..default() });
                world.run_system_once(watch_for_close_ups).unwrap();
            }
            world.get::<CascadeShadowConfig>(sun).unwrap().bounds.clone()
        };
        assert_eq!(bounds_after(&[1.7]), bounds_after(&[1.0, 1.7]));
        assert_eq!(bounds_after(&[1.7]), bounds_after(&[9.0, 1.7]));
        assert_ne!(bounds_after(&[1.7]), bounds_after(&[9.0]));
    }

    #[test]
    fn half_floats() {
        assert_eq!((half(1.0), half(0.5), half(0.75)), (0x3c00, 0x3800, 0x3a00));
    }
}
