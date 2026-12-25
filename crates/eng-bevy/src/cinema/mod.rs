//! The new look: a scanned sky that lights the scene and is mirrored in the sea, smoothing over several frames,
//! and a camera with film in it. All of it comes from a text file and does nothing until [`Cinema`] is inserted.

mod file;
mod finish;

pub use file::*;
pub use finish::Finish;

use crate::{
    look::{Look, distance_to_person, is_close, sun_direction},
    models::{CameraCut, SceneStatus, check_status},
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneSet},
};
use bevy::{
    anti_alias::{
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    asset::AssetPath,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    gltf::DefaultGltfImageSampler,
    image::ImageSamplerDescriptor,
    light::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight,
        ShadowFilteringMethod, Skybox,
    },
    pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};
use eng_sim::Light;
use std::path::Path;

/// The look in use. Insert it before the app starts, together with a [`Look`] for the same light.
#[derive(Resource, Clone, Debug)]
pub struct Cinema {
    file: LookFile,
    choice: SkyChoice,
    sky: SkyFile,
}

impl Cinema {
    pub fn load(path: &Path, light: Light) -> Result<Self, String> {
        let file = LookFile::load(path)?;
        let Some(choice) = file.skies.iter().find(|s| s.light == light).cloned() else {
            return Err(format!("{} has no sky for {light:?}", path.display()));
        };
        let sky = SkyFile::load(&beside(path, &choice.sky))?;
        if let Some(sun) = sky.sun {
            let ours = (-sun_direction(light).normalize().y).asin().to_degrees();
            if (ours - sun.elevation).abs() > 0.5 {
                return Err(format!(
                    "{}: its sun is {:.1} degrees high, but {light:?} has it at {ours:.1}",
                    choice.sky.display(),
                    sun.elevation
                ));
            }
        }
        Ok(Self { file, choice, sky })
    }

    pub fn sky_name(&self) -> String {
        self.choice.sky.display().to_string()
    }

    /// Whether pictures only look right after several frames of real motion.
    pub fn collects_frames(&self, look: &Look) -> bool {
        self.file.step(look.quality).smoothing == Smoothing::Frames
    }
}

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        let on = resource_exists::<Cinema>;
        app.add_plugins(finish::FinishPlugin)
            // Before anything asks for a model.
            .add_systems(PreStartup, (load_sky, filter_textures).run_if(on))
            .add_systems(PostStartup, light_the_world.run_if(on))
            .add_systems(PreUpdate, (dress_cameras, wait_for_sky.after(check_status)).run_if(on))
            .add_systems(Update, (forget_after_cuts, watch_for_close_ups).in_set(SceneSet::Draw).run_if(on));
    }
}

#[derive(Resource)]
struct Sky {
    background: Handle<Image>,
    reflections: Handle<Image>,
    diffuse: Handle<Image>,
}

fn load_sky(mut commands: Commands, cinema: Res<Cinema>, assets: Res<AssetServer>) {
    let load = |file: &Path| assets.load(AssetPath::from_path_buf(file.to_owned()));
    commands.insert_resource(Sky {
        background: load(&cinema.sky.background),
        reflections: load(&cinema.sky.reflections),
        diffuse: load(&cinema.sky.diffuse),
    });
}

fn wait_for_sky(sky: Res<Sky>, assets: Res<AssetServer>, mut status: ResMut<SceneStatus>) {
    let ready = [&sky.background, &sky.reflections, &sky.diffuse].iter().all(|image| assets.is_loaded(*image));
    if !ready && *status == SceneStatus::Ready {
        *status = SceneStatus::Loading;
    }
}

/// Without a renderer, as in tests, there is no sampler to set.
fn filter_textures(cinema: Res<Cinema>, look: Res<Look>, sampler: Option<Res<DefaultGltfImageSampler>>) {
    let samples = cinema.file.step(look.quality).texture_samples;
    if let Some(sampler) = sampler {
        sampler.set(&ImageSamplerDescriptor { anisotropy_clamp: samples, ..ImageSamplerDescriptor::linear() });
    }
}

fn light_the_world(mut commands: Commands, cinema: Res<Cinema>, look: Res<Look>) {
    let shadows = cinema.file.step(look.quality).shadows;
    commands.insert_resource(DirectionalLightShadowMap { size: shadows.size });
    let (direction, lux, color) = match cinema.sky.sun {
        Some(sun) => (sun_direction(look.light), sun.lux, sun.color),
        None => (Vec3::new(-0.2, -1.0, 0.1), cinema.choice.overhead_lux, Vec3::ONE),
    };
    if lux == 0.0 {
        return;
    }
    // Strength belongs in `illuminance`, and a color above 1 would be cut off by some tools.
    let most = color.max_element();
    commands.spawn((
        DirectionalLight {
            illuminance: lux * most,
            color: Color::linear_rgb(color.x / most, color.y / most, color.z / most),
            shadow_maps_enabled: true,
            // See `look.rs`.
            shadow_depth_bias: 0.002,
            ..default()
        },
        spread(shadows, false),
        Transform::default().looking_to(direction, Vec3::Y),
    ));
}

/// How the shadow maps are spread over the distance. `close` is for faces, as in `look.rs`.
fn spread(shadows: Shadows, close: bool) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: shadows.maps,
        first_cascade_far_bound: if close && shadows.maps > 2 { shadows.first.min(2.0) } else { shadows.first },
        maximum_distance: shadows.reach,
        ..default()
    }
    .build()
}

fn watch_for_close_ups(
    cinema: Res<Cinema>,
    look: Res<Look>,
    eye: Res<Eye>,
    frame: Res<CurrentFrame>,
    mut suns: Query<&mut CascadeShadowConfig, With<DirectionalLight>>,
    mut close: Local<bool>,
) {
    let nearest = frame.0.characters.iter().map(|c| distance_to_person(eye.position, c.value.position));
    let now = is_close(nearest.fold(f64::INFINITY, f64::min), *close);
    if std::mem::replace(&mut *close, now) != now {
        for mut maps in &mut suns {
            *maps = spread(cinema.file.step(look.quality).shadows, now);
        }
    }
}

/// Old frames don't fit after the camera jumps, or after everything moves with [`Origin`].
fn forget_after_cuts(cut: Res<CameraCut>, origin: Res<Origin>, mut cameras: Query<&mut TemporalAntiAliasing>) {
    if cut.0 || origin.is_changed() {
        cameras.iter_mut().for_each(|mut camera| camera.reset = true);
    }
}

/// Turns the sky, whose sun is at -z, so that its sun is where `direction` comes from.
fn turn_to_sun(direction: Vec3) -> Quat {
    Quat::from_rotation_y(direction.x.atan2(direction.z))
}

fn dress_cameras(
    mut commands: Commands,
    cinema: Res<Cinema>,
    look: Res<Look>,
    sky: Res<Sky>,
    cameras: Query<Entity, Added<SceneCamera>>,
) {
    let Cinema { file: LookFile { film, haze, .. }, choice, sky: scan } = &*cinema;
    let step = cinema.file.step(look.quality);
    let rotation = turn_to_sun(sun_direction(look.light));
    let exposure = Exposure { ev100: choice.ev100 };
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        camera.insert((
            Hdr,
            // Ambient occlusion and smoothing over frames can't be combined with multisampling.
            Msaa::Off,
            exposure,
            Skybox { image: Some(sky.background.clone()), brightness: scan.nits, rotation },
            EnvironmentMapLight {
                diffuse_map: sky.diffuse.clone(),
                specular_map: sky.reflections.clone(),
                intensity: scan.nits,
                rotation,
                ..default()
            },
            haze_like(scan, haze, exposure),
            match film.tone {
                Tone::Neutral => Tonemapping::TonyMcMapface,
                Tone::Film => Tonemapping::AgX,
            },
            grade(film),
        ));
        match step.smoothing {
            Smoothing::Off => {}
            Smoothing::Edges => {
                camera.insert(Smaa { preset: SmaaPreset::Medium });
            }
            Smoothing::Frames => {
                camera.insert((TemporalAntiAliasing::default(), ShadowFilteringMethod::Temporal));
            }
        }
        let occlusion = match step.occlusion {
            Occlusion::Off => None,
            Occlusion::Low => Some(ScreenSpaceAmbientOcclusionQualityLevel::Low),
            Occlusion::High => Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            Occlusion::Ultra => Some(ScreenSpaceAmbientOcclusionQualityLevel::Ultra),
        };
        if let Some(quality_level) = occlusion {
            camera.insert(ScreenSpaceAmbientOcclusion { quality_level, ..default() });
        }
        if step.glare && film.glare > 0.0 {
            camera.insert(Bloom { intensity: film.glare, ..Bloom::NATURAL });
        }
        if step.finish {
            // Grain only hides itself in motion if it changes, and `Finish` does that alone.
            camera.insert(Finish { grain: film.grain, corners: film.corners, sharpness: film.sharpness });
        }
    }
}

/// Haze takes the color of the sky at the horizon, and glows below the sun.
fn haze_like(sky: &SkyFile, haze: &Haze, exposure: Exposure) -> DistanceFog {
    let color = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
    // Bevy multiplies the glow by the sunlight and the exposure, but not the color.
    let glow = sky.sun.map_or(Vec3::ZERO, |sun| {
        (sky.horizon_at_sun - sky.horizon).max(Vec3::ZERO) / (sun.color * sun.lux).max(Vec3::splat(1.0))
    });
    DistanceFog {
        color: color(sky.horizon * exposure.exposure()),
        directional_light_color: if glow == Vec3::ZERO { Color::NONE } else { color(glow) },
        directional_light_exponent: haze.sun_focus,
        falloff: FogFalloff::from_visibility(haze.visibility_km * 1000.0),
    }
}

fn grade(film: &Film) -> ColorGrading {
    let part = ColorGradingSection { contrast: film.contrast, ..default() };
    ColorGrading {
        global: ColorGradingGlobal { temperature: film.warmth, post_saturation: film.saturation, ..default() },
        shadows: part,
        midtones: part,
        highlights: part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_turns_to_the_sun() {
        for light in [Light::Noon, Light::Morning, Light::Sunset] {
            let to_sun = -sun_direction(light).normalize();
            let height = to_sun.y;
            let in_sky = Vec3::new(0.0, height, -(1.0 - height * height).sqrt());
            assert!((turn_to_sun(-to_sun) * in_sky).distance(to_sun) < 1e-5, "{light:?}");
        }
    }
}
