//! Keys that change light, quality and effects while a scene plays, a tour that steps through them, and text on the
//! picture that says what is on. For [`crate::orbit`].

use crate::{
    cinema::{Cinema, DrawnShare, Shifted, load_all_skies},
    look::{Look, Quality, Without},
    orbit::{Around, SCREEN, Sharpness, scene_camera, view_key},
    scene::*,
    surface::Wetness,
    water::WaterMirror,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::{PrimaryWindow, WindowMode},
};
use eng_sim::{Follow, Light};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use serde::Deserialize;
use std::path::Path;

pub const KEYS: [&str; 14] = [
    "Space       next stop of the tour (B: back)",
    "C           stay with her, or fly freely while she sails on",
    "L           light: sunset, morning, noon, grey day, night",
    "P           picture: smooth, beautiful, max, every pixel",
    "X           leave out one effect, to see what it does",
    "T           wet or dry",
    "1 2 3 ...   views",
    "Drag        turn around the point. Right drag: look around",
    "Scroll      closer and further",
    "W A S D     move. Q E: down and up. Shift: faster",
    "- and =     faster or sharper picture",
    "R           start again",
    "F           full screen",
    "H           hide or show this. Escape twice: quit",
];

const LIGHTS: [Light; 5] = [Light::Sunset, Light::Morning, Light::Noon, Light::Overcast, Light::Night];

/// How much the picture may cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Level {
    Smooth,
    #[default]
    Beautiful,
    /// As sharp as the window, however slow that is.
    Max,
    /// The same without building the picture up from smaller ones, to compare.
    EveryPixel,
}

const LEVELS: [Level; 4] = [Level::Smooth, Level::Beautiful, Level::Max, Level::EveryPixel];

/// One thing to do without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum LeftOut {
    #[default]
    Nothing,
    Shadows,
    CornerShade,
    SkyLight,
    Mirror,
    Glow,
    Smoothing,
}

const LEFT_OUT: [LeftOut; 7] = [
    LeftOut::Nothing,
    LeftOut::Shadows,
    LeftOut::CornerShade,
    LeftOut::SkyLight,
    LeftOut::Mirror,
    LeftOut::Glow,
    LeftOut::Smoothing,
];

fn after<T: Copy + PartialEq>(all: &[T], now: T) -> T {
    let at = all.iter().position(|one| *one == now).unwrap_or(0);
    all[(at + 1) % all.len()]
}

/// What is on now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    light: Light,
    level: Level,
    left_out: LeftOut,
    wet: bool,
}

/// How wet is wet.
const SOAKED: f32 = 0.85;

impl Shown {
    fn light(&self) -> &'static str {
        match self.light {
            Light::Sunset => "sunset",
            Light::Morning => "morning",
            Light::Noon => "noon",
            Light::Overcast => "grey day",
            Light::Night => "night",
        }
    }

    fn level(&self) -> &'static str {
        match self.level {
            Level::Smooth => "smooth (fastest)",
            Level::Beautiful => "beautiful",
            Level::Max => "max",
            Level::EveryPixel => "max with every pixel drawn (slowest)",
        }
    }

    fn left_out(&self) -> &'static str {
        match self.left_out {
            LeftOut::Nothing => "all effects on",
            LeftOut::Shadows => "WITHOUT shadows from the sun",
            LeftOut::CornerShade => "WITHOUT soft shade in corners",
            LeftOut::SkyLight => "WITHOUT light from the sky",
            LeftOut::Mirror => "WITHOUT mirror images in the water",
            LeftOut::Glow => "WITHOUT glow around bright light",
            LeftOut::Smoothing => "WITHOUT smooth edges",
        }
    }

    fn look(&self) -> Look {
        let quality = if self.level == Level::Smooth { Quality::Low } else { Quality::Medium };
        Look { light: self.light, quality }
    }

    fn without(&self) -> Without {
        let out = |what| self.left_out == what;
        Without {
            shadows: out(LeftOut::Shadows),
            occlusion: out(LeftOut::CornerShade),
            smoothing: out(LeftOut::Smoothing),
            glow: out(LeftOut::Glow),
            sky_light: out(LeftOut::SkyLight),
            ..default()
        }
    }

    fn share(&self) -> DrawnShare {
        if self.level == Level::EveryPixel { DrawnShare::default() } else { DrawnShare::BUILT_UP }
    }

    /// At its full size, instead of as large as the machine can draw smoothly.
    fn full_size(&self) -> bool {
        matches!(self.level, Level::Max | Level::EveryPixel)
    }

    fn mirror(&self) -> bool {
        self.level != Level::Smooth && self.left_out != LeftOut::Mirror
    }
}

/// One stop of a `*.tour.ron`, which is a list of them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// What to look at.
    pub say: String,
    /// One of the scenario's.
    pub camera: String,
    /// The camera stays in its place in the world.
    #[serde(default)]
    pub free: bool,
    pub light: Light,
    #[serde(default)]
    pub level: Level,
    #[serde(default)]
    pub left_out: LeftOut,
    #[serde(default)]
    pub wet: bool,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Tour(pub Vec<Stop>);

impl Tour {
    pub fn load(path: &Path, cameras: &[eng_sim::Camera]) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let stops: Vec<Stop> = ron::from_str(&text).map_err(|e| format!("{}:{e}", path.display()))?;
        match stops.iter().find(|stop| cameras.iter().all(|camera| camera.name != stop.camera)) {
            Some(stop) => Err(format!("{}: the scenario has no camera `{}`", path.display(), stop.camera)),
            None => Ok(Self(stops)),
        }
    }
}

#[derive(Resource, Default)]
struct Showing {
    now: Option<Shown>,
    stop: Option<usize>,
    help: bool,
    /// Seconds in which Escape quits.
    leaving: f32,
}

/// Text at the bottom of the picture.
#[derive(Resource, Default, PartialEq)]
struct Caption {
    lines: Vec<String>,
    /// Seconds left. Help stays until somebody hides it.
    left: f32,
}

#[derive(Component)]
struct CaptionPlate;

pub struct ShowPlugin;

impl Plugin for ShowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tour>()
            .insert_resource(Showing { help: true, ..default() })
            .init_resource::<Caption>()
            .add_systems(Startup, (make_plate, load_all_skies.run_if(resource_exists::<Cinema>)))
            // Before the new camera and the new light are dressed, or one picture would show it bare.
            .add_systems(First, new_camera)
            .add_systems(Update, (choose, soak, draw).chain().before(SceneSet::Camera));
    }
}

#[allow(clippy::too_many_arguments)]
fn choose(
    keys: Res<ButtonInput<KeyCode>>,
    (data, frame, tour): (Res<SceneData>, Res<CurrentFrame>, Res<Tour>),
    (mut look, mut without): (ResMut<Look>, ResMut<Without>),
    (mut mirror, mut share): (ResMut<WaterMirror>, ResMut<DrawnShare>),
    (mut sharpness, window): (ResMut<Sharpness>, Single<&Window, With<PrimaryWindow>>),
    mut exit: MessageWriter<AppExit>,
    mut around: ResMut<Around>,
    mut cut: ResMut<crate::models::CameraCut>,
    mut showing: ResMut<Showing>,
    mut caption: ResMut<Caption>,
    time: Res<Time<Real>>,
) {
    let level = if look.quality == Quality::Low { Level::Smooth } else { Level::Beautiful };
    let before = *showing.now.get_or_insert(Shown { light: look.light, level, left_out: LeftOut::Nothing, wet: false });
    let mut now = before;
    let mut say = None;
    let passed = time.delta_secs().min(0.5);
    showing.leaving = (showing.leaving - passed).max(0.0);
    if keys.just_pressed(KeyCode::Escape) {
        if showing.leaving > 0.0 {
            exit.write(AppExit::Success);
        }
        showing.leaving = 5.0;
        say = Some("Press Escape again to quit".into());
    }
    if keys.just_pressed(KeyCode::KeyL) {
        now.light = after(&LIGHTS, now.light);
        say = Some(format!("Light: {}", now.light()));
    }
    if keys.just_pressed(KeyCode::KeyP) {
        now.level = after(&LEVELS, now.level);
        say = Some(format!("Picture: {}", now.level()));
    }
    if keys.just_pressed(KeyCode::KeyX) {
        now.left_out = after(&LEFT_OUT, now.left_out);
        say = Some(now.left_out().into());
    }
    if keys.just_pressed(KeyCode::KeyT) {
        now.wet = !now.wet;
        say = Some(if now.wet { "Wet" } else { "Dry" }.into());
    }
    if keys.just_pressed(KeyCode::KeyC) {
        cut.0 |= around.let_go_or_follow(&data.scenario.cameras, &frame.0);
        say = Some(match around.following() {
            Follow::World => "Flying freely: W A S D moves, drag turns. C: back to her".into(),
            Follow::FollowPosition(name) | Follow::FollowPose(name) => {
                format!("Staying with the {name}. C: fly freely")
            }
        });
    }
    let cameras = &data.scenario.cameras;
    if let Some(view) = view_key(&keys, around.camera, cameras.len()) {
        say = Some(format!("View: {}", cameras[view].name));
    }
    let stops = tour.0.len();
    let to = match (stops, showing.stop) {
        (0, _) => None,
        (_, stop) if keys.just_pressed(KeyCode::Space) => Some(stop.map_or(0, |stop| (stop + 1) % stops)),
        (_, stop) if keys.just_pressed(KeyCode::KeyB) => Some(stop.map_or(0, |stop| (stop + stops - 1) % stops)),
        _ => None,
    };
    if let Some(to) = to {
        let stop = &tour.0[to];
        if let Some(camera) = cameras.iter().position(|camera| camera.name == stop.camera) {
            around.free = stop.free;
            around.see(camera, cameras, &frame.0);
            cut.0 = true;
        }
        now = Shown { light: stop.light, level: stop.level, left_out: stop.left_out, wet: stop.wet };
        showing.stop = Some(to);
        say = Some(format!("{} of {stops}: {}", to + 1, stop.say));
    }
    if now != before {
        look.set_if_neq(now.look());
        without.set_if_neq(now.without());
        mirror.0 = now.mirror();
        if now.level != before.level {
            sharpness.choose_again(now.full_size());
            share.set_if_neq(now.share());
        }
        showing.now = Some(now);
    }

    if keys.just_pressed(KeyCode::KeyH) {
        showing.help = !showing.help;
        caption.left = 0.0;
    } else if say.is_some() {
        showing.help = false;
    }
    caption.left = (caption.left - passed).max(0.0);
    let state = format!("{}, {}, {}{}", now.light(), now.level(), now.left_out(), if now.wet { ", wet" } else { "" });
    if let Some(say) = say {
        caption.lines = vec![say, format!("Now: {state}"), "Space: next   H: all keys".into()];
        caption.left = 9.0;
    } else if showing.help {
        let keys = KEYS.iter().skip(if stops == 0 { 1 } else { 0 }).map(|line| line.to_string());
        caption.lines = keys.chain([String::new(), format!("Now: {state}")]).collect();
    } else if caption.left == 0.0 {
        // A full screen has no title to read it in.
        let full = window.mode != WindowMode::Windowed;
        let speed = full.then(|| format!("{:.0} pictures a second", sharpness.last_fps));
        if caption.lines != Vec::from_iter(speed.clone()) {
            caption.lines = speed.into_iter().collect();
        }
    }
}

/// A look sets how wet things are whenever the light changes, so this has the last word.
fn soak(showing: Res<Showing>, cinema: Option<ResMut<Cinema>>, mut wetness: ResMut<Wetness>, mut soaked: Local<bool>) {
    let wet = showing.now.is_some_and(|now| now.wet);
    if wet && wetness.0 < SOAKED {
        wetness.0 = SOAKED;
    } else if !wet && *soaked {
        match cinema {
            // It sets its own again.
            Some(mut cinema) => cinema.set_changed(),
            None => wetness.0 = 0.0,
        }
    }
    *soaked = wet;
}

/// Simpler than undoing everything the last light and quality added to it.
fn new_camera(
    mut commands: Commands,
    look: Res<Look>,
    without: Res<Without>,
    share: Option<Res<DrawnShare>>,
    old: Query<(Entity, &bevy::camera::RenderTarget, Option<&Shifted>), With<SceneCamera>>,
    mut dressed: Local<Option<(Look, Without, Option<DrawnShare>)>>,
) {
    let wanted = Some((*look, *without, share.as_deref().copied()));
    if dressed.is_some() && *dressed != wanted {
        for (camera, target, shifted) in &old {
            let target = shifted.map_or(target, |shifted| &shifted.0);
            commands.entity(camera).despawn();
            commands.spawn(scene_camera(target.clone()));
        }
    }
    *dressed = wanted;
}

fn make_plate(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        CaptionPlate,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(written(&[]))),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Visibility::Hidden,
        RenderLayers::layer(SCREEN),
    ));
}

fn draw(
    caption: Res<Caption>,
    window: Single<&Window, With<PrimaryWindow>>,
    plate: Single<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<CaptionPlate>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Vec<String>>,
) {
    let (mut place, mut visible, material) = plate.into_inner();
    visible.set_if_neq(if caption.lines.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    if caption.lines.is_empty() {
        return;
    }
    let image = written(&caption.lines);
    let size = image.size().as_vec2();
    if *last != caption.lines {
        last.clone_from(&caption.lines);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color_texture = Some(images.add(image));
        }
    }
    let window = window.physical_size().as_vec2().max(Vec2::ONE);
    // Whole pixels stay sharp.
    let widest = (window * 0.96 / size).min_element();
    let enlarged = (window.y / 480.0).round().min(widest.floor()).max(1.0).min(widest);
    let part = size * enlarged / window;
    let margin = Vec2::splat(0.02 * window.y) / window;
    let wanted =
        Transform::from_translation((Vec2::splat(-0.5) + margin + part / 2.0).extend(0.1)).with_scale(part.extend(1.0));
    place.set_if_neq(wanted);
}

const LINE: usize = 11;
const EDGE: usize = 5;

/// Light letters on a dark plate.
fn written(lines: &[String]) -> Image {
    let columns = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0);
    let (width, height) = (columns * 8 + 2 * EDGE, lines.len() * LINE + 2 * EDGE - 3);
    let mut pixels = [8, 10, 14, 165].repeat(width * height);
    for (row, line) in lines.iter().enumerate() {
        for (column, letter) in line.chars().enumerate() {
            let shape = BASIC_FONTS.get(letter).or_else(|| BASIC_FONTS.get('?')).unwrap_or_default();
            for (y, bits) in shape.into_iter().enumerate() {
                for x in (0..8).filter(|x| bits >> x & 1 == 1) {
                    let at = (EDGE + row * LINE + y) * width + EDGE + column * 8 + x;
                    pixels[at * 4..][..4].copy_from_slice(&[245, 240, 228, 255]);
                }
            }
        }
    }
    let size = Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut image = Image::new(size, TextureDimension::D2, pixels, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = bevy::image::ImageSampler::nearest();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_goes_around() {
        let mut light = Light::Sunset;
        for _ in LIGHTS {
            light = after(&LIGHTS, light);
        }
        assert_eq!(light, Light::Sunset);
        assert_eq!(after(&LEVELS, Level::EveryPixel), Level::Smooth);
        assert_eq!(after(&LEFT_OUT, LeftOut::Smoothing), LeftOut::Nothing);
    }

    #[test]
    fn leaving_out_changes_one_thing() {
        let all = Shown { light: Light::Noon, level: Level::Beautiful, left_out: LeftOut::Nothing, wet: false };
        for left_out in LEFT_OUT.into_iter().skip(1) {
            let one = Shown { left_out, ..all };
            assert!(one.without() != all.without() || one.mirror() != all.mirror(), "{left_out:?}");
            assert_eq!(one.look(), all.look());
        }
        assert!(!Shown { level: Level::Smooth, ..all }.mirror());
    }

    #[test]
    fn only_the_last_level_draws_every_pixel() {
        let shown = |level| Shown { light: Light::Noon, level, left_out: LeftOut::Nothing, wet: false };
        for level in LEVELS {
            assert_eq!(shown(level).share().0 == 1.0, level == Level::EveryPixel, "{level:?}");
        }
        let [max, every] = [Level::Max, Level::EveryPixel].map(shown);
        assert!(max.full_size() && every.full_size());
        assert_eq!((max.look(), max.without()), (every.look(), every.without()));
    }

    #[test]
    fn letters_are_on_the_plate() {
        let image = written(&["Hi".into(), "there".into()]);
        assert_eq!(image.size(), UVec2::new(5 * 8 + 10, 2 * 11 + 7));
        let light = image.data.unwrap().chunks(4).filter(|pixel| pixel[3] == 255).count();
        assert!((60..400).contains(&light), "{light}");
        assert!(KEYS.iter().all(|line| line.chars().all(|letter| BASIC_FONTS.get(letter).is_some())));
    }

    #[test]
    fn the_tour_in_this_repo_fits_its_scenario() {
        let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
        let scenario = std::fs::read_to_string(scenarios.join("live_sunset.scenario.ron")).unwrap();
        let scenario: eng_sim::Scenario = ron::from_str(&scenario).unwrap();
        let tour = Tour::load(&scenarios.join("live_sunset.tour.ron"), &scenario.cameras).unwrap();
        assert!(tour.0.iter().all(|stop| stop.say.len() < 90), "too long for a small window");
        assert!(Tour::load(&scenarios.join("live_sunset.tour.ron"), &scenario.cameras[..1]).is_err());
    }
}
