//! Sun, sky, haze, exposure and picture quality. Works without a scenario too: insert a [`Look`]
//! and spawn a camera with [`SceneCamera`].

use crate::scene::{Origin, SceneCamera, SceneSet};
use bevy::{
    anti_alias::smaa::{Smaa, SmaaPreset},
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, DirectionalLightShadowMap,
        GeneratedEnvironmentMapLight, Skybox, atmosphere::ScatteringMedium, light_consts::lux,
    },
    pbr::{
        AtmosphereSettings, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion,
        ScreenSpaceAmbientOcclusionQualityLevel,
    },
    post_process::bloom::Bloom,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use eng_sim::Light;

/// The Milestone 1 presets. Budgets are in the blueprint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    Low,
    #[default]
    Medium,
}

/// What the light and picture quality should be. Read when a [`SceneCamera`] appears.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Look {
    pub light: Light,
    pub quality: Quality,
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        // The sky lights everything, so there is no extra flat light.
        app.insert_resource(GlobalAmbientLight::NONE)
            .add_systems(PostStartup, light_the_world.run_if(resource_exists::<Look>))
            .add_systems(PreUpdate, dress_cameras.run_if(resource_exists::<Look>))
            .add_systems(Update, keep_sea_level.in_set(SceneSet::Draw));
    }
}

struct Sun {
    /// The way the light travels.
    direction: Vec3,
    lux: f32,
    /// Camera exposure. Higher is darker.
    ev100: f32,
}

/// Throwaway experiment: `LOOK` switches everything on, and lists what to leave out.
pub(crate) fn spike(name: &str) -> bool {
    std::env::var("LOOK").is_ok_and(|off| !off.split(',').any(|o| o == name))
}

fn sun(light: Light) -> Sun {
    if spike("sun") {
        let ev = std::env::var("EV").ok().and_then(|v| v.parse().ok()).unwrap_or(13.0);
        return Sun { direction: Vec3::new(0.79, -0.30, -0.62), lux: lux::RAW_SUNLIGHT, ev100: ev };
    }
    // Clear skies use sunlight from outside the atmosphere: the sky dims and reddens it.
    let (direction, lux, ev100) = match light {
        Light::Noon => (Vec3::new(-0.4, -1.0, 0.3), lux::RAW_SUNLIGHT, 14.2),
        Light::Morning => (Vec3::new(-1.0, -0.35, 0.2), lux::RAW_SUNLIGHT, 13.4),
        Light::Sunset => (Vec3::new(1.0, -0.12, 0.2), lux::RAW_SUNLIGHT, 12.0),
        Light::Overcast => (Vec3::new(-0.2, -1.0, 0.1), 2_500.0, 11.2),
    };
    Sun { direction, lux, ev100 }
}

fn light_the_world(mut commands: Commands, look: Res<Look>, mut media: ResMut<Assets<ScatteringMedium>>) {
    let sun = sun(look.light);
    let shadows = match look.quality {
        Quality::Low => (2, 1024, 150.0),
        Quality::Medium => (3, 2048, 250.0),
    };
    let shadows = if spike("shadows") { (4, 4096, 140.0) } else { shadows };
    commands.insert_resource(DirectionalLightShadowMap { size: shadows.1 });
    commands.spawn((
        DirectionalLight {
            illuminance: sun.lux,
            shadow_maps_enabled: true,
            contact_shadows_enabled: spike("contact"),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: shadows.0,
            first_cascade_far_bound: 20.0,
            maximum_distance: shadows.2,
            ..default()
        }
        .build(),
        Transform::default().looking_to(sun.direction, Vec3::Y),
    ));
    if spike("volumetric") {
        commands.spawn((
            bevy::light::FogVolume { density_factor: 0.0012, absorption: 0.05, scattering: 0.6, ..default() },
            Transform::from_scale(Vec3::new(400.0, 40.0, 400.0)).with_translation(Vec3::Y * 15.0),
        ));
    }
    if look.light != Light::Overcast {
        // Beyond the drawn water the planet shows, so it is as dark as the sea.
        let air = Atmosphere {
            ground_albedo: Vec3::new(0.03, 0.05, 0.06),
            ..Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256)))
        };
        commands.spawn((Transform::from_xyz(0.0, -air.inner_radius, 0.0), air));
    }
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
            Smaa { preset: smaa },
            ScreenSpaceAmbientOcclusion { quality_level: occlusion, ..default() },
        ));
        if look.quality == Quality::Medium {
            camera.insert(Bloom::NATURAL);
        }
        if std::env::var("LOOK").is_ok() {
            let deck = std::env::var("DOF").ok().and_then(|v| v.parse::<f32>().ok());
            if spike("ssao") {
                camera.insert(ScreenSpaceAmbientOcclusion {
                    quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Ultra,
                    ..default()
                });
            }
            if spike("contact") {
                camera.insert(bevy::pbr::ContactShadows { linear_steps: 32, thickness: 0.15, length: 0.6 });
            }
            if spike("ssr") {
                camera.insert(bevy::pbr::ScreenSpaceReflections { linear_steps: 32, ..default() });
            }
            if spike("taa") {
                camera.remove::<Smaa>();
                camera.insert((
                    bevy::anti_alias::taa::TemporalAntiAliasing::default(),
                    bevy::light::ShadowFilteringMethod::Temporal,
                ));
            }
            if spike("volumetric") {
                camera.insert(bevy::light::VolumetricFog {
                    ambient_intensity: 0.0,
                    jitter: 0.5,
                    step_count: 48,
                    ..default()
                });
            }
            if spike("autoexposure") && std::env::var("AUTO").is_ok() {
                camera.insert(bevy::post_process::auto_exposure::AutoExposure::default());
            }
            if let Some(focal_distance) = deck {
                camera.insert(bevy::post_process::dof::DepthOfField {
                    mode: bevy::post_process::dof::DepthOfFieldMode::Bokeh,
                    focal_distance,
                    aperture_f_stops: 2.8,
                    ..default()
                });
            }
            if spike("grade") {
                use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
                let part = |contrast, saturation, lift| ColorGradingSection { contrast, saturation, lift, ..default() };
                camera.insert(ColorGrading {
                    global: ColorGradingGlobal { post_saturation: 1.08, ..default() },
                    shadows: part(1.0, 1.0, 0.0),
                    midtones: part(1.05, 1.02, 0.0),
                    highlights: part(1.03, 1.0, 0.0),
                });
            }
            camera.insert(Bloom { intensity: 0.22, ..Bloom::NATURAL });
            if std::env::var("AGX").is_ok() {
                camera.insert(Tonemapping::AgX);
            }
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
    fn half_floats() {
        assert_eq!((half(1.0), half(0.5), half(0.75)), (0x3c00, 0x3800, 0x3a00));
    }
}
