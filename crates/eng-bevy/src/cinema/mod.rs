//! The new look: a scanned sky that lights the scene and is mirrored in the sea, smoothing over several frames,
//! and a camera with film in it. All of it comes from a text file and does nothing until [`Cinema`] is inserted.

mod beams;
mod clouds;
mod day;
mod daylight;
mod drips;
mod file;
mod finish;
mod flats;
mod fog;
mod gleam;
mod haze;
mod join;
mod last;
mod lightning;
mod mixed_sky;
mod most_dots;
mod rain;
pub(crate) mod replaced;
mod roofs;
#[cfg(test)]
mod tests;

pub use beams::{Beams, Dust};
pub(crate) use clouds::CloudsNow;
pub use daylight::{Clock, Daylight};
pub use file::*;
pub use finish::Finish;
pub use flats::{Flat, Flats};
pub(crate) use flats::{FlatsNear, Listed, add_flats, find as find_flats};
pub use gleam::Gleam;
pub(crate) use haze::add_air;
pub(crate) use haze::draw as draw_haze;
pub use haze::{Air, Haze};
pub use join::{DrawnShare, JoinWork, SkipEmptyPass};
pub(crate) use join::{Joining, Shifted};
pub use last::{HalfGlow, LastSteps};
pub use most_dots::MostDots;
pub use rain::{Rain, RainDetail, Rainy};
pub(crate) use rain::{falls_or_drips, rings};
pub(crate) use roofs::all_triangles;
pub(crate) use roofs::{MOST_NEAR, Roofs, follow as follow_roofs};

use crate::{
    look::{Look, Without, close_up, distance_to_person, sun_direction},
    models::{CameraCut, SceneStatus, check_status},
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneSet, to_render},
    smoke::Smoky,
    surface::Wetness,
};
use bevy::{
    anti_alias::{
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    asset::AssetPath,
    camera::{Exposure, Hdr, RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    gltf::DefaultGltfImageSampler,
    image::ImageSamplerDescriptor,
    light::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight,
        ShadowFilteringMethod, SimulationLightSystems, Skybox,
    },
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::TextureViewDimension,
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    },
};
use day::DayFile;
use eng_sim::Light;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// The look in use. Insert it before the app starts, together with a [`Look`] for the same light.
#[derive(Resource, Clone, Debug)]
pub struct Cinema {
    path: PathBuf,
    file: LookFile,
    pub(crate) choice: SkyChoice,
    pub(crate) sky: Scan,
    /// Only to measure what more cost.
    one_shadow_sample: bool,
    /// Four corner shading samples in each pixel instead of six. Only to measure.
    fewer_corner_samples: bool,
}

/// The sky of a look.
#[derive(Clone, Debug)]
pub(crate) enum Scan {
    /// Scanned or painted at one hour.
    Still(SkyFile),
    /// Any hour.
    Day(Arc<DayFile>),
}

impl Cinema {
    /// How the film is developed when it is so dark, from 0 to 1.
    fn grade(&self, night: f32) -> Grade {
        let day = self.choice.grade.unwrap_or(self.file.film.grade);
        let Some(dark) = &self.choice.night_grade else { return day };
        let mixed = day.mix(dark, night);
        // Exactly 1 is developed with another shader, and that would have to be made ready at dusk.
        Grade { dim_saturation: mixed.dim_saturation.min(0.999), ..mixed }
    }

    /// For measuring. Cameras that are there already keep what they have.
    pub(crate) fn shade_corners(&mut self, occlusion: Occlusion, fewer_samples: bool) {
        self.fewer_corner_samples = fewer_samples;
        self.file.medium.occlusion = occlusion;
    }

    /// The same for shadows: how wide each map is, and one sample instead of eight. Returns whether the size changed.
    pub(crate) fn shape_shadows(&mut self, size: usize, one_sample: bool) -> bool {
        self.one_shadow_sample = one_sample;
        std::mem::replace(&mut self.file.medium.shadows.size, size) != size
    }

    pub(crate) fn shadow_size(&self) -> usize {
        self.file.medium.shadows.size
    }

    pub fn load(path: &Path, light: Light) -> Result<Self, String> {
        let file = LookFile::load(path)?;
        let own = file.skies.iter().find(|s| s.light == light);
        let Some(choice) = own.or(file.skies.iter().find(|s| s.whole_day())) else {
            return Err(format!("{} has no sky for {light:?}", path.display()));
        };
        let choice = SkyChoice { light, ..choice.clone() };
        let from = beside(path, &choice.sky);
        let sky = match choice.whole_day() {
            true => Scan::Day(DayFile::load(&from)?.into()),
            false => Scan::Still(SkyFile::load(&from)?),
        };
        if let Scan::Still(SkyFile { sun: Some(sun), .. }) = &sky {
            let ours = (-sun_direction(light).normalize().y).asin().to_degrees();
            if !(ours - 0.5..=ours + 0.5).contains(&sun.elevation) {
                return Err(format!(
                    "{}: its sun is {:.1} degrees high, but {light:?} has it at {ours:.1}",
                    choice.sky.display(),
                    sun.elevation
                ));
            }
        }
        Ok(Self { path: path.to_owned(), file, choice, sky, one_shadow_sample: false, fewer_corner_samples: false })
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
        !without.smoothing && self.file.step(look.quality).smoothing == Smoothing::Frames
    }
}

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        let on = resource_exists::<Cinema>;
        replaced::replace(app);
        app.add_plugins((
            clouds::plugin,
            finish::FinishPlugin,
            fog::plugin,
            lightning::plugin,
            mixed_sky::plugin,
            haze::HazePlugin,
            beams::BeamsPlugin,
            join::JoinPlugin,
            most_dots::MostDotsPlugin,
            last::LastPlugin,
            gleam::GleamPlugin,
            rain::RainPlugin,
        ))
        .init_resource::<Without>()
        .init_resource::<OverheadLight>()
        .init_resource::<LitFromAbove>()
        .init_resource::<Wetness>()
        // Before anything asks for a model.
        .add_systems(PreStartup, (load_sky, filter_textures).run_if(on))
        .add_systems(
            PreUpdate,
            (
                // The sky and the sun must always be those of the same light.
                (change_light, (load_sky, make_wet, make_rain).run_if(resource_exists_and_changed::<Cinema>)).chain(),
                daylight::tell,
                light_the_world,
                dress_cameras,
                daylight::follow,
                wait_for_sky.after(check_status),
            )
                .chain()
                .run_if(on),
        )
        .add_systems(
            PostUpdate,
            see_below_deck
                .after(follow_roofs)
                .before(SimulationLightSystems::UpdateDirectionalLightCascades)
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

/// `asked` is how wet the scene was made before any look had a say.
fn make_wet(cinema: Res<Cinema>, mut wetness: ResMut<Wetness>, mut asked: Local<Option<f32>>) {
    let asked = *asked.get_or_insert(wetness.0);
    wetness.0 = asked.max(cinema.choice.wetness);
}

/// As with [`make_wet`]. A game may set another number at any time: it holds until the light changes.
fn make_rain(cinema: Res<Cinema>, mut rain: ResMut<Rain>, mut asked: Local<Option<f32>>) {
    let asked = *asked.get_or_insert(rain.0);
    rain.0 = asked.max(cinema.choice.rain);
}

/// The light this look shines with.
#[derive(Component)]
struct ScannedLight;

/// On the camera that develops the picture.
#[derive(Component)]
struct Graded;

#[derive(Resource)]
pub(crate) struct Sky {
    background: Handle<Image>,
    pub(crate) reflections: Handle<Image>,
    diffuse: Handle<Image>,
    /// What those are painted from, if the day goes by.
    day: Option<DaySky>,
}

struct DaySky {
    /// As in [`day::PICTURES`].
    hours: Vec<[Handle<Image>; day::PICTURES.len()]>,
    /// The same skies in a few dots, for the processor.
    small: Vec<Handle<Image>>,
    /// How much shows through the clouds.
    through: Handle<Image>,
}

impl Sky {
    /// Everything that comes from files.
    fn files(&self) -> Vec<&Handle<Image>> {
        match &self.day {
            None => vec![&self.background, &self.reflections, &self.diffuse],
            Some(day) => day.hours.iter().flatten().chain(&day.small).chain([&day.through]).collect(),
        }
    }

    /// Pictures the processor can read, and how much of each shines now.
    pub(crate) fn readable(&self, now: &Daylight) -> Vec<(Handle<Image>, f32)> {
        match (&self.day, now.mixed) {
            (Some(day), Some((first, part))) => {
                vec![(day.small[first].clone(), 1.0 - part), (day.small[first + 1].clone(), part)]
            }
            _ => vec![(self.reflections.clone(), 1.0)],
        }
    }
}

fn load_sky(
    mut commands: Commands,
    cinema: Res<Cinema>,
    assets: Res<AssetServer>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let load = |file: &Path| assets.load(AssetPath::from_path_buf(file.to_owned()));
    let sky = match (&cinema.sky, images) {
        (Scan::Still(sky), _) => Sky {
            background: load(&sky.background),
            reflections: load(&sky.reflections),
            diffuse: load(&sky.diffuse),
            day: None,
        },
        (Scan::Day(file), Some(mut images)) => {
            let [background, reflections, diffuse] = mixed_sky::canvases().map(|image| images.add(image));
            let hours = 0..file.hours();
            let day = DaySky {
                hours: hours.clone().map(|n| day::PICTURES.map(|which| load(&file.picture(n, which)))).collect(),
                small: hours.map(|n| load(&file.picture(n, "small"))).collect(),
                through: load(&file.through()),
            };
            Sky { background, reflections, diffuse, day: Some(day) }
        }
        (Scan::Day(_), None) => return,
    };
    commands.insert_resource(sky);
}

/// Keeps the skies of all lights, so that another light is there at once.
#[derive(Resource)]
struct AllSkies(#[allow(dead_code)] Vec<Handle<Image>>);

/// For programs in which people change the light. A sky that can't be read says so when it is asked for.
pub(crate) fn load_all_skies(mut commands: Commands, cinema: Res<Cinema>, assets: Res<AssetServer>) {
    let skies = cinema
        .file
        .skies
        .iter()
        .filter(|choice| !choice.whole_day())
        .filter_map(|choice| SkyFile::load(&beside(&cinema.path, &choice.sky)).ok());
    let files = skies.flat_map(|sky| [sky.background, sky.reflections, sky.diffuse]);
    commands.insert_resource(AllSkies(files.map(|file| assets.load(AssetPath::from_path_buf(file))).collect()));
}

fn wait_for_sky(sky: Res<Sky>, assets: Res<AssetServer>, images: Res<Assets<Image>>, mut status: ResMut<SceneStatus>) {
    let parts = sky.files();
    // Anything but six square faces would stop the graphics card.
    if let Some(flat) = parts.iter().find(|part| images.get(**part).is_some_and(|image| !is_cubemap(image))) {
        let file = assets.get_path(*flat).map(|path| path.to_string()).unwrap_or_default();
        *status = SceneStatus::Failed(format!("{file} isn't a cubemap"));
    } else if let Some(missing) = parts.iter().find(|part| assets.load_state(**part).is_failed()) {
        // Another light, chosen while the scene runs. There is nothing to show in its place.
        let file = assets.get_path(*missing).map(|path| path.to_string()).unwrap_or_default();
        *status = SceneStatus::Failed(format!("{file} can't be read"));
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

/// What becomes of the light from straight above that a sky without a sun adds. Its shadows on deck are so soft that they
/// can hardly be seen, but their maps cost as much as those of a sun.
#[derive(Resource, clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverheadLight {
    Shadowed,
    /// Whatever keeps rain off keeps it off too, see `roofs.rs`. Only for surfaces from the cooker. It shines through
    /// everything else.
    #[default]
    Roofed,
    /// It shines through everything.
    Unshadowed,
    /// Only the sky shines.
    Off,
}

/// Whether such a light is there now and stops at roofs.
#[derive(Resource, Default)]
pub(crate) struct LitFromAbove {
    roofed: bool,
    /// The eye is below a deck, so the light has shadow maps after all.
    maps: bool,
}

impl LitFromAbove {
    /// Whether surfaces have to look for roofs themselves.
    pub(crate) fn by_roofs(&self) -> bool {
        self.roofed && !self.maps
    }
}

/// Below a deck, nearly everything in the picture would be too bright, also people and whatever has a plain material. And
/// little else is in the picture then, so the maps can be paid for. A top high up on a mast is no such roof.
fn see_below_deck(
    mut above: ResMut<LitFromAbove>,
    (roofs, eye, origin): (Res<Roofs>, Res<Eye>, Res<Origin>),
    mut lights: Query<&mut DirectionalLight, With<ScannedLight>>,
) {
    if !above.roofed {
        return;
    }
    let up = roofs.over(to_render(eye.position, &origin));
    // On the edge it doesn't go back and forth.
    let maps = if above.maps { (0.1..5.0).contains(&up) } else { (0.3..4.0).contains(&up) };
    if maps != above.maps {
        above.maps = maps;
        lights.iter_mut().for_each(|mut light| light.shadow_maps_enabled = maps);
    }
}

fn light_the_world(
    mut commands: Commands,
    cinema: Res<Cinema>,
    look: Res<Look>,
    without: Res<Without>,
    (now, overhead, mut roofed): (Res<Daylight>, Res<OverheadLight>, ResMut<LitFromAbove>),
    old: Query<Entity, With<ScannedLight>>,
) {
    if !cinema.is_changed() && !look.is_changed() && !without.is_changed() && !overhead.is_changed() {
        return;
    }
    old.iter().for_each(|light| commands.entity(light).despawn());
    let shadows = cinema.file.step(look.quality).shadows;
    commands.insert_resource(DirectionalLightShadowMap { size: shadows.size });
    let (direction, (lux, color)) = match now.sun {
        Some(sun) => (now.goes, daylight::shine(sun)),
        None => (Vec3::NEG_Y, (cinema.choice.overhead_lux, Color::WHITE)),
    };
    let above = now.sun.is_none();
    let by_roofs = above && lux > 0.0 && *overhead == OverheadLight::Roofed && !without.shadows;
    *roofed = LitFromAbove { roofed: by_roofs, maps: false };
    if above && (lux == 0.0 || *overhead == OverheadLight::Off) {
        return;
    }
    commands.spawn((
        ScannedLight,
        // Also for the studio, where one object can be alone on layer 1.
        RenderLayers::from_layers(&[0, 1]),
        DirectionalLight {
            illuminance: lux,
            color,
            shadow_maps_enabled: !without.shadows && lux > 0.0 && !(above && *overhead != OverheadLight::Shadowed),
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

/// Where sunlight goes. The look may turn the sun's direction, but not its height.
pub(crate) fn light_direction(light: Light, choice: &SkyChoice) -> Vec3 {
    Quat::from_rotation_y(choice.turn.to_radians()) * sun_direction(light)
}

/// Turns the sky, whose sun is at -z, so that its sun is where `direction` comes from.
pub(crate) fn turn_to_sun(direction: Vec3) -> Quat {
    Quat::from_rotation_y(direction.x.atan2(direction.z))
}

fn dress_cameras(
    mut commands: Commands,
    cinema: Res<Cinema>,
    look: Res<Look>,
    without: Res<Without>,
    (share, skip, steps): (Res<DrawnShare>, Res<SkipEmptyPass>, Res<LastSteps>),
    (sky, now): (Res<Sky>, Res<Daylight>),
    cameras: Query<(Entity, &Camera, Option<&RenderTarget>), Added<SceneCamera>>,
) {
    let Cinema { file: LookFile { film, .. }, choice, .. } = &*cinema;
    let mut step = cinema.file.step(look.quality);
    if without.smoothing {
        step.smoothing = Smoothing::Off;
        if step.occlusion == Occlusion::OverFrames {
            // Nothing adds the pictures up.
            step.occlusion = Occlusion::High;
        }
    }
    step.haze &= !without.haze;
    step.finish &= !without.finish;
    if without.occlusion {
        step.occlusion = Occlusion::Off;
    }
    step.glare &= !without.glow;
    let Daylight { rotation, nits, ev100, .. } = *now;
    let (sunlight, sun) = now.sunlight();
    let grade = cinema.grade(now.night);
    let exposure = Exposure { ev100 };
    for (scene, settings, target) in &cameras {
        let fewer = step.smoothing == Smoothing::Frames && share.0 < 1.0;
        // The camera of the finished picture, if it isn't the one that draws the scene.
        let last = match fewer {
            true => join::split(&mut commands, scene, target, settings.order, share.0, (*skip, *steps)),
            false => scene,
        };
        let mut camera = commands.entity(scene);
        camera.insert((
            Hdr,
            // Ambient occlusion and smoothing over frames can't be combined with multisampling.
            Msaa::Off,
            exposure,
            Skybox { image: Some(sky.background.clone()), brightness: nits, rotation },
        ));
        if !without.sky_light {
            camera.insert(EnvironmentMapLight {
                diffuse_map: sky.diffuse.clone(),
                specular_map: sky.reflections.clone(),
                intensity: nits,
                rotation,
                ..default()
            });
        }
        match step.smoothing {
            Smoothing::Off => {}
            Smoothing::Edges => {
                camera.insert(Smaa { preset: SmaaPreset::Medium });
            }
            Smoothing::Frames if fewer => {
                camera.insert(ShadowFilteringMethod::Temporal);
            }
            Smoothing::Frames => {
                camera.insert((TemporalAntiAliasing::default(), ShadowFilteringMethod::Temporal));
            }
        }
        if cinema.one_shadow_sample {
            camera.insert(ShadowFilteringMethod::Hardware2x2);
        }
        let occlusion = match step.occlusion {
            Occlusion::Off => None,
            Occlusion::Low => Some(ScreenSpaceAmbientOcclusionQualityLevel::Low),
            // As many samples in each direction as `High`, but one direction instead of three.
            Occlusion::OverFrames => Some(ScreenSpaceAmbientOcclusionQualityLevel::Custom {
                slice_count: 1,
                samples_per_slice_side: if cinema.fewer_corner_samples { 2 } else { 3 },
            }),
            Occlusion::High => Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            Occlusion::Ultra => Some(ScreenSpaceAmbientOcclusionQualityLevel::Ultra),
        };
        if let Some(quality_level) = occlusion {
            camera.insert(ScreenSpaceAmbientOcclusion {
                quality_level,
                radius: cinema.file.corners.reach,
                // See `corners.wesl`.
                constant_object_thickness: cinema.file.corners.thickness * if without.dry_corners { -1.0 } else { 1.0 },
            });
        }
        if step.haze {
            camera.insert(Haze {
                sky: sky.reflections.clone(),
                rotation,
                nits,
                visibility: choice.visibility_km * 1000.0,
                clear: choice.clear_m,
                sun: now.from(),
                tint: choice.haze_tint,
                band: choice.haze_band.to_radians(),
                glow: now.haze_glow(choice.haze_glow),
                mist: if look.quality == crate::look::Quality::Low { 0.0 } else { choice.mist },
                low_clouds: if look.quality == crate::look::Quality::Low { 0.0 } else { choice.low_clouds },
                everywhere: without.sparing_haze,
                background: sky.background.clone(),
                sky_height: if without.moving_sky || look.quality == crate::look::Quality::Low {
                    0.0
                } else {
                    choice.sky_height
                },
                drifts: 1.0 - now.night,
            });
        }
        if step.haze && choice.fog.is_some() && !without.fog {
            camera.insert(fog::Foggy);
        }
        if choice.beams_m > 0.0 && !without.beams && look.quality != crate::look::Quality::Low {
            camera.insert(Beams { clear: choice.beams_m, uneven: 0.6, sun: now.sun.is_some() });
        }
        if !without.rain && step.rain(look.quality) != RainDetail::Off {
            let sky = sky.reflections.clone();
            let detail = step.rain(look.quality);
            let (veil, drops, rings) = (!without.rain_veil, !without.rain_drops, !without.rain_rings);
            camera.insert(Rainy { sky, rotation, nits, sunlight, sun, detail, veil, drops, rings });
        }
        camera.insert(Smoky { sky: sky.reflections.clone(), rotation, nits, sunlight, sun });
        if !without.wet_mirror && step.wet_mirror(look.quality) {
            let (sky, one_ray) = (sky.reflections.clone(), !without.one_mirror_ray);
            camera.insert(Gleam { sky, rotation, nits, sunlight, sun, one_ray });
        }
        let mut camera = commands.entity(last);
        camera.insert((
            Hdr,
            match film.tone {
                Tone::Neutral => Tonemapping::TonyMcMapface,
                Tone::Film => Tonemapping::AgX,
            },
            color(&grade),
            Graded,
        ));
        if step.glare && grade.glare > 0.0 {
            camera.insert(Bloom { intensity: grade.glare, ..Bloom::NATURAL });
        }
        if step.finish {
            // Grain only hides itself in motion if it changes, and `Finish` does that alone.
            let sharpness = film.sharpness + if fewer { share.sharpness() } else { 0.0 };
            camera.insert(Finish { grain: film.grain, corners: film.dark_edges, sharpness });
            // The grain hides steps between dark tones too, and this costs 6 powers a pixel.
            camera.insert(DebandDither::Disabled);
        }
    }
}

/// What a grey card reflects. Contrast leaves it as it is.
const MIDDLE_GREY: f32 = 0.18;

/// Twice a grey card. Less light than this is dim.
const DIM: f32 = 0.36;

fn color(film: &Grade) -> ColorGrading {
    // Bevy's own contrast cuts dark colors off to black. A power curve bends them like film does.
    let part = ColorGradingSection {
        gamma: 1.0 / film.contrast,
        gain: MIDDLE_GREY.powf(1.0 / film.contrast - 1.0),
        ..default()
    };
    let mut global = ColorGradingGlobal { temperature: film.warmth, post_saturation: film.saturation, ..default() };
    if film.dim_saturation != 1.0 {
        // Bevy 0.20.1 mixes highlights into the edge between shadows and midtones, so all that is dim is a midtone here.
        global.midtones_range = -1.0..DIM;
    }
    let dim = ColorGradingSection { saturation: film.dim_saturation, ..part };
    ColorGrading { global, shadows: dim, midtones: dim, highlights: part }
}
