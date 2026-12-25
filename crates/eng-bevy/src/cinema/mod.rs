//! The new look: a scanned sky that lights the scene and is mirrored in the sea, smoothing over several frames,
//! and a camera with film in it. All of it comes from a text file and does nothing until [`Cinema`] is inserted.

mod file;
mod finish;
mod join;
#[cfg(test)]
mod tests;

pub use file::*;
pub use finish::Finish;

use crate::{
    look::{Look, Without, close_up, distance_to_person, sun_direction},
    models::{CameraCut, SceneStatus, check_status},
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneSet},
};
use bevy::{
    anti_alias::{
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    asset::AssetPath,
    camera::{Exposure, Hdr, RenderTarget, visibility::RenderLayers},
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
    render::{
        render_resource::TextureViewDimension,
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    },
};
use eng_sim::Light;
use std::path::{Path, PathBuf};

/// The look in use. Insert it before the app starts, together with a [`Look`] for the same light.
#[derive(Resource, Clone, Debug)]
pub struct Cinema {
    path: PathBuf,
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
            if !(ours - 0.5..=ours + 0.5).contains(&sun.elevation) {
                return Err(format!(
                    "{}: its sun is {:.1} degrees high, but {light:?} has it at {ours:.1}",
                    choice.sky.display(),
                    sun.elevation
                ));
            }
        }
        Ok(Self { path: path.to_owned(), file, choice, sky })
    }

    /// The same look in another light.
    pub fn in_light(&self, light: Light) -> Result<Self, String> {
        Self::load(&self.path, light)
    }

    pub fn sky_name(&self) -> String {
        self.choice.sky.display().to_string()
    }

    /// Whether pictures only look right after several frames of real motion.
    pub fn collects_frames(&self, look: &Look, without: &Without) -> bool {
        !without.smoothing && matches!(self.file.step(look.quality).smoothing, Smoothing::Frames | Smoothing::Fewer(_))
    }
}

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        let on = resource_exists::<Cinema>;
        app.add_plugins((finish::FinishPlugin, join::JoinPlugin))
            .init_resource::<Without>()
            // Before anything asks for a model.
            .add_systems(PreStartup, (load_sky, filter_textures).run_if(on))
            .add_systems(
                PreUpdate,
                (
                    // The sky and the sun must always be those of the same light.
                    (change_light, load_sky.run_if(resource_exists_and_changed::<Cinema>)).chain(),
                    light_the_world,
                    dress_cameras,
                    wait_for_sky.after(check_status),
                )
                    .chain()
                    .run_if(on),
            )
            .add_systems(Update, (forget_after_cuts, watch_for_close_ups).in_set(SceneSet::Draw).run_if(on));
    }
}

/// Someone may ask for another light while the program runs, as the studio does.
fn change_light(mut cinema: ResMut<Cinema>, look: Res<Look>, mut status: ResMut<SceneStatus>) {
    if cinema.choice.light != look.light {
        match cinema.in_light(look.light) {
            Ok(other) => *cinema = other,
            Err(problem) => *status = SceneStatus::Failed(problem),
        }
    }
}

/// The light this look shines with.
#[derive(Component)]
struct ScannedLight;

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

fn wait_for_sky(sky: Res<Sky>, assets: Res<AssetServer>, images: Res<Assets<Image>>, mut status: ResMut<SceneStatus>) {
    let parts = [&sky.background, &sky.reflections, &sky.diffuse];
    // Anything but six square faces would stop the graphics card.
    if let Some(flat) = parts.iter().find(|part| images.get(**part).is_some_and(|image| !is_cubemap(image))) {
        let file = assets.get_path(*flat).map(|path| path.to_string()).unwrap_or_default();
        *status = SceneStatus::Failed(format!("{file} isn't a cubemap"));
    } else if *status == SceneStatus::Ready && !parts.iter().all(|part| assets.is_loaded(*part)) {
        *status = SceneStatus::Loading;
    }
}

fn is_cubemap(image: &Image) -> bool {
    let size = image.texture_descriptor.size;
    let view = image.texture_view_descriptor.as_ref().and_then(|view| view.dimension);
    size.width == size.height && size.depth_or_array_layers == 6 && view == Some(TextureViewDimension::Cube)
}

/// Only counts for textures that load after it, so another quality keeps the samples the program started with.
/// Without a renderer, as in tests, there is no sampler to set.
fn filter_textures(cinema: Res<Cinema>, look: Res<Look>, sampler: Option<Res<DefaultGltfImageSampler>>) {
    let samples = cinema.file.step(look.quality).texture_samples;
    if let Some(sampler) = sampler {
        sampler.set(&ImageSamplerDescriptor { anisotropy_clamp: samples, ..ImageSamplerDescriptor::linear() });
    }
}

fn light_the_world(
    mut commands: Commands,
    cinema: Res<Cinema>,
    look: Res<Look>,
    without: Res<Without>,
    old: Query<Entity, With<ScannedLight>>,
) {
    if !cinema.is_changed() && !look.is_changed() && !without.is_changed() {
        return;
    }
    old.iter().for_each(|light| commands.entity(light).despawn());
    let shadows = cinema.file.step(look.quality).shadows;
    commands.insert_resource(DirectionalLightShadowMap { size: shadows.size });
    let (direction, lux, color) = match cinema.sky.sun {
        Some(sun) => (sun_direction(look.light), sun.lux, sun.color),
        None => (Vec3::NEG_Y, cinema.choice.overhead_lux, Vec3::ONE),
    };
    if lux == 0.0 {
        return;
    }
    // Strength belongs in `illuminance`, and a color above 1 would be cut off by some tools.
    let most = color.max_element();
    commands.spawn((
        ScannedLight,
        // Also for the studio, where one object can be alone on layer 1.
        RenderLayers::from_layers(&[0, 1]),
        DirectionalLight {
            illuminance: lux * most,
            color: Color::linear_rgb(color.x / most, color.y / most, color.z / most),
            shadow_maps_enabled: !without.shadows,
            // See `look.rs`.
            shadow_depth_bias: 0.002,
            ..default()
        },
        spread(shadows, f64::INFINITY),
        Transform::default().looking_to(direction, Vec3::Z),
    ));
}

/// How the shadow maps are spread over the distance, while the nearest person is `distance` metres away. As in
/// `look.rs`, a face gets a map of its own if the step pays for three.
fn spread(shadows: Shadows, distance: f64) -> CascadeShadowConfig {
    let mut maps = CascadeShadowConfigBuilder {
        num_cascades: shadows.maps,
        first_cascade_far_bound: shadows.first,
        maximum_distance: shadows.reach,
        ..default()
    }
    .build();
    if let Some(reach) = close_up(distance).filter(|_| shadows.maps == MOST_MAPS) {
        maps.bounds.insert(0, reach);
    }
    maps
}

fn watch_for_close_ups(
    cinema: Res<Cinema>,
    look: Res<Look>,
    eye: Res<Eye>,
    frame: Res<CurrentFrame>,
    mut suns: Query<&mut CascadeShadowConfig, With<DirectionalLight>>,
) {
    let nearest = frame.0.characters.iter().map(|c| distance_to_person(eye.position, c.value.position));
    let wanted = spread(cinema.file.step(look.quality).shadows, nearest.fold(f64::INFINITY, f64::min));
    for mut maps in &mut suns {
        if maps.bounds != wanted.bounds {
            *maps = wanted.clone();
        }
    }
}

/// Old frames don't fit after the camera jumps, or after everything moves with [`Origin`]. Shifting them along isn't
/// possible from here: Bevy keeps the last positions of meshes on the graphics card.
fn forget_after_cuts(
    cut: Res<CameraCut>,
    origin: Res<Origin>,
    mut cameras: Query<&mut TemporalAntiAliasing>,
    mut joined: Query<&mut join::Joined>,
) {
    if cut.0 || origin.is_changed() {
        cameras.iter_mut().for_each(|mut camera| camera.reset = true);
        joined.iter_mut().for_each(|mut camera| camera.fresh = true);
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
    without: Res<Without>,
    sky: Res<Sky>,
    cameras: Query<(Entity, &Camera, Option<&RenderTarget>), Added<SceneCamera>>,
) {
    let Cinema { file: LookFile { film, haze, .. }, choice, sky: scan, .. } = &*cinema;
    let mut step = cinema.file.step(look.quality);
    if without.smoothing {
        step.smoothing = Smoothing::Off;
    }
    if without.occlusion {
        step.occlusion = Occlusion::Off;
    }
    step.glare &= !without.glow;
    let rotation = turn_to_sun(sun_direction(look.light));
    let exposure = Exposure { ev100: choice.ev100 };
    for (scene, settings, target) in &cameras {
        // The camera of the finished picture, if it isn't the one that draws the scene.
        let last = match step.smoothing {
            Smoothing::Fewer(share) => join::split(&mut commands, scene, target, settings.order, share),
            _ => scene,
        };
        let mut camera = commands.entity(scene);
        camera.insert((
            Hdr,
            // Ambient occlusion and smoothing over frames can't be combined with multisampling.
            Msaa::Off,
            exposure,
            Skybox { image: Some(sky.background.clone()), brightness: scan.nits, rotation },
            haze_like(scan, haze, exposure),
        ));
        if !without.sky_light {
            camera.insert(EnvironmentMapLight {
                diffuse_map: sky.diffuse.clone(),
                specular_map: sky.reflections.clone(),
                intensity: scan.nits,
                rotation,
                ..default()
            });
        }
        match step.smoothing {
            Smoothing::Off => {}
            Smoothing::Edges => {
                camera.insert(Smaa { preset: SmaaPreset::Medium });
            }
            Smoothing::Frames => {
                camera.insert((TemporalAntiAliasing::default(), ShadowFilteringMethod::Temporal));
            }
            Smoothing::Fewer(_) => {
                camera.insert(ShadowFilteringMethod::Temporal);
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
        let mut camera = commands.entity(last);
        camera.insert((
            Hdr,
            match film.tone {
                Tone::Neutral => Tonemapping::TonyMcMapface,
                Tone::Film => Tonemapping::AgX,
            },
            grade(film),
        ));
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

/// What a grey card reflects. Contrast leaves it as it is.
const MIDDLE_GREY: f32 = 0.18;

fn grade(film: &Film) -> ColorGrading {
    // Bevy's own contrast cuts dark colors off to black. A power curve bends them like film does.
    let part = ColorGradingSection {
        gamma: 1.0 / film.contrast,
        gain: MIDDLE_GREY.powf(1.0 / film.contrast - 1.0),
        ..default()
    };
    ColorGrading {
        global: ColorGradingGlobal { temperature: film.warmth, post_saturation: film.saturation, ..default() },
        shadows: part,
        midtones: part,
        highlights: part,
    }
}
