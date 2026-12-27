//! A camera for looking around with a mouse or trackpad. It turns and zooms around a point, which moves along with
//! whatever the scenario's camera follows. The scene is drawn into a picture of its own, so that a slow graphics card can
//! draw fewer pixels than the window has.

use crate::{
    look::{Look, Quality},
    models::{CameraCut, SceneStatus},
    play::PlayAgain,
    scene::*,
};
use bevy::{
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::{
        gestures::PinchGesture,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    render::{
        RenderApp,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::TextureFormat,
    },
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};
use eng_core::{DQuat, DVec3, Pose};
use eng_ocean::{GerstnerOcean, WaterSurface};
use eng_sim::{Camera as View, Follow, Frame};

pub const CONTROLS: &str = "Drag: turn around the ship.  Scroll or pinch: closer and further.  Right drag: look around.
W A S D, Q E: move, down and up.  1 2 3 ...: other views.  R: start again.  F: full screen.
- and =: faster or sharper picture.  Escape: quit.";

/// Metres above the water that the camera stays.
const ABOVE_WATER: f64 = 0.45;
const NEAREST: f64 = 0.4;
const FURTHEST: f64 = 900.0;

/// Where the camera is, seen from the point it turns around.
#[derive(Clone, Debug, PartialEq)]
struct Orbit {
    follow: Follow,
    /// In the space of what it follows.
    focus: DVec3,
    /// Radians, from the heading of what it follows if that turns the camera too.
    yaw: f64,
    pitch: f64,
    distance: f64,
    fov_deg: f64,
}

/// The way an object points, without its rolling and pitching. A camera that did those too would make people seasick.
fn heading(rotation: DQuat) -> f64 {
    let back = rotation * DVec3::Z;
    back.x.atan2(back.z)
}

impl Orbit {
    fn from(view: &View, time: f64) -> Self {
        let now = view.view(time);
        let away = now.position - now.look_at;
        let distance = away.length().max(NEAREST);
        Self {
            follow: view.follow.clone(),
            focus: now.look_at,
            yaw: away.x.atan2(away.z),
            pitch: -(away.y / distance).clamp(-1.0, 1.0).asin(),
            distance,
            fov_deg: now.fov_deg,
        }
    }

    fn base(&self, frame: &Frame) -> Pose {
        let object = |name: &str| frame.objects.iter().find(|o| o.name == name).map(|o| o.value).unwrap_or_default();
        match &self.follow {
            Follow::World => Pose::IDENTITY,
            Follow::FollowPosition(name) => Pose { rotation: DQuat::IDENTITY, ..object(name) },
            Follow::FollowPose(name) => object(name),
        }
    }

    fn rotation(&self, base: &Pose) -> DQuat {
        DQuat::from_rotation_y(heading(base.rotation) + self.yaw) * DQuat::from_rotation_x(self.pitch)
    }

    fn eye(&self, frame: &Frame) -> Eye {
        let base = self.base(frame);
        let rotation = self.rotation(&base);
        let position = base.point_to_world(self.focus) + rotation * DVec3::Z * self.distance;
        Eye { position, rotation, fov_deg: self.fov_deg }
    }

    /// Turns around the point.
    fn turn(&mut self, by: Vec2) {
        self.yaw -= by.x as f64;
        self.pitch = (self.pitch - by.y as f64).clamp(-1.5, 1.5);
    }

    /// Turns the head: the camera stays and the point moves.
    fn look(&mut self, by: Vec2, frame: &Frame) {
        let base = self.base(frame);
        let stays = self.eye(frame).position;
        self.turn(by);
        self.focus = base.point_to_local(stays - self.rotation(&base) * DVec3::Z * self.distance);
    }

    /// `by` is right, up and back in metres, seen from the camera.
    fn walk(&mut self, by: DVec3, frame: &Frame) {
        let base = self.base(frame);
        let level = DQuat::from_rotation_y(heading(base.rotation) + self.yaw);
        self.focus += base.rotation.inverse() * (level * by);
    }

    fn zoom(&mut self, by: f64) {
        self.distance = (self.distance * by).clamp(NEAREST, FURTHEST);
    }

    /// Part of the way to another one.
    fn towards(&mut self, other: &Self, part: f64) {
        self.focus = self.focus.lerp(other.focus, part);
        self.yaw += (other.yaw - self.yaw) * part;
        self.pitch += (other.pitch - self.pitch) * part;
        self.distance *= (other.distance / self.distance).powf(part);
    }
}

/// How many of the window's pixels to draw, along each side.
#[derive(Resource, Debug)]
struct Sharpness {
    now: f32,
    /// What turned out to be too much for this machine.
    too_much: f32,
    /// Somebody chose it with the keys.
    chosen: bool,
    seconds: f32,
    frames: u32,
    last_fps: f32,
}

const DULLEST: f32 = 0.35;

impl Default for Sharpness {
    fn default() -> Self {
        Self { now: 0.0, too_much: f32::INFINITY, chosen: false, seconds: -2.0, frames: 0, last_fps: 0.0 }
    }
}

impl Sharpness {
    /// Counts one picture. Every two seconds it chooses again, for at least `goal` pictures a second.
    fn count(&mut self, seconds: f32, goal: f32) {
        // Something else happened, such as a covered window.
        if seconds > 1.0 {
            (self.seconds, self.frames) = (-1.0, 0);
            return;
        }
        self.seconds += seconds;
        if self.seconds <= 0.0 {
            return;
        }
        self.frames += 1;
        if self.seconds < 2.0 {
            return;
        }
        let fps = self.frames as f32 / self.seconds;
        (self.last_fps, self.seconds, self.frames) = (fps, 0.0, 0);
        if self.chosen {
            return;
        }
        let before = self.now;
        if fps < goal {
            self.too_much = self.too_much.min(self.now);
            // Half of the way there, because not everything gets faster with fewer pixels.
            self.now = (self.now * (fps / goal).sqrt().clamp(0.7, 0.95)).max(DULLEST);
        } else if fps > goal * 1.4 && self.now * 1.12 < self.too_much {
            self.now = (self.now * 1.12).min(1.0);
        }
        if self.now != before {
            // The first pictures of a new size say nothing.
            self.seconds = -0.5;
        }
    }
}

/// Marks what shows the picture in the window.
#[derive(Component)]
struct Screen;

/// The camera that looks at it. What draws the sea has to leave it out.
#[derive(Component, ExtractComponent, Clone, Copy)]
#[extract_app(RenderApp)]
pub struct ShowsPicture;

#[derive(Resource)]
struct Picture(Handle<Image>);

#[derive(Resource)]
struct Sea(Option<GerstnerOcean>);

#[derive(Resource, Default)]
struct Around {
    wanted: Option<Orbit>,
    shown: Option<Orbit>,
    camera: usize,
}

pub struct OrbitPlugin;

impl Plugin for OrbitPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<ShowsPicture>::default())
            .init_resource::<Around>()
            .init_resource::<Sharpness>()
            .add_systems(Startup, setup)
            .add_systems(Update, (other_keys, fit, turn).chain().before(SceneSet::Camera));
    }
}

const SCREEN: usize = 7;

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    data: Res<SceneData>,
) {
    let picture = images.add(picture(UVec2::new(64, 64)));
    commands.spawn((SceneCamera, Camera3d::default(), RenderTarget::Image(picture.clone().into())));
    // Shows the picture, enlarged to the window. Nothing lights or changes it on the way.
    commands.spawn((
        ShowsPicture,
        Camera3d::default(),
        Camera { order: 1, ..default() },
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed { width: 1.0, height: 1.0 },
            near: 0.0,
            far: 2.0,
            ..OrthographicProjection::default_3d()
        }),
        Tonemapping::None,
        DebandDither::Disabled,
        Msaa::Off,
        Transform::from_xyz(0.0, 0.0, 1.0),
        RenderLayers::layer(SCREEN),
    ));
    commands.spawn((
        Screen,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(picture.clone()),
            unlit: true,
            ..default()
        })),
        RenderLayers::layer(SCREEN),
    ));
    commands.insert_resource(Picture(picture));
    commands.insert_resource(Sea(data.sea.clone().and_then(|sea| GerstnerOcean::new(sea).ok())));
}

fn picture(size: UVec2) -> Image {
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

/// Keeps the picture as large as the window and the machine allow.
#[allow(clippy::too_many_arguments)]
fn fit(
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    picture_now: Res<Picture>,
    screen: Single<&MeshMaterial3d<StandardMaterial>, With<Screen>>,
    mut sharpness: ResMut<Sharpness>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (time, look, status): (Res<Time<Real>>, Res<Look>, Res<SceneStatus>),
    mut said: Local<f32>,
) {
    let full = window.physical_size();
    if full.x == 0 || full.y == 0 {
        return;
    }
    let low = look.quality == Quality::Low;
    if sharpness.now == 0.0 {
        // About a million pixels to begin with, which even a small graphics card can draw.
        sharpness.now = (1.2e6 / full.as_vec2().element_product()).sqrt().clamp(DULLEST, 1.0);
    }
    let ready = matches!(*status, SceneStatus::Ready);
    if ready {
        sharpness.count(time.delta_secs(), if low { 45.0 } else { 28.0 });
    }
    let size = (full.as_vec2() * sharpness.now).round().as_uvec2().max(UVec2::splat(16));
    if images.get(&picture_now.0).is_none_or(|image| image.size() != size) {
        let _ = images.insert(&picture_now.0, picture(size));
        // Or the material keeps showing the old one.
        let _ = materials.get_mut(&screen.0);
    }
    *said += time.delta_secs();
    if *said > 0.5 {
        *said = 0.0;
        window.title = if ready {
            let fps = sharpness.last_fps;
            format!(
                "{fps:.0} pictures a second, {} x {}  |  Drag: turn  Scroll: zoom  1-9: views  R: again",
                size.x, size.y
            )
        } else {
            "Loading. The first time takes a minute or two...".into()
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn other_keys(
    keys: Res<ButtonInput<KeyCode>>,
    data: Res<SceneData>,
    frame: Res<CurrentFrame>,
    mut around: ResMut<Around>,
    mut sharpness: ResMut<Sharpness>,
    mut again: ResMut<PlayAgain>,
    mut cut: ResMut<CameraCut>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        again.now = true;
        cut.0 = true;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
    for (key, by) in [(KeyCode::Minus, 1.0 / 1.2), (KeyCode::Equal, 1.2)] {
        if keys.just_pressed(key) {
            sharpness.now = (sharpness.now * by).clamp(DULLEST, 1.0);
            sharpness.chosen = true;
        }
    }
    let cameras = &data.scenario.cameras;
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    let mut chosen = digits.iter().position(|key| keys.just_pressed(*key));
    if keys.just_pressed(KeyCode::Tab) {
        chosen = Some((around.camera + 1) % cameras.len().max(1));
    }
    if around.wanted.is_none() {
        chosen = Some(0);
    }
    if let Some((index, view)) = chosen.and_then(|index| Some((index, cameras.get(index)?))) {
        let orbit = Orbit::from(view, frame.0.time);
        *around = Around { wanted: Some(orbit.clone()), shown: Some(orbit), camera: index };
        cut.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn turn(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut pinches: MessageReader<PinchGesture>,
    time: Res<Time<Real>>,
    frame: Res<CurrentFrame>,
    sea: Res<Sea>,
    mut around: ResMut<Around>,
    mut eye: ResMut<Eye>,
) {
    let Around { wanted: Some(wanted), shown: Some(shown), .. } = &mut *around else { return };
    let seconds = time.delta_secs().min(0.1);
    let axis = |plus, minus| keys.pressed(plus) as i8 as f32 - keys.pressed(minus) as i8 as f32;

    let arrows = Vec2::new(axis(KeyCode::ArrowRight, KeyCode::ArrowLeft), axis(KeyCode::ArrowDown, KeyCode::ArrowUp));
    wanted.turn(arrows * seconds * -0.8);
    // The same movement of the hand turns less through a long lens.
    let lens = (wanted.fov_deg as f32 / 50.0).min(1.0);
    if buttons.pressed(MouseButton::Left) {
        wanted.turn(mouse.delta * 0.005);
    } else if buttons.pressed(MouseButton::Right) {
        wanted.look(mouse.delta * -0.003 * lens, &frame.0);
    }

    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    let pinched: f32 = pinches.read().map(|pinch| pinch.0).sum();
    wanted.zoom((-0.1 * lines.clamp(-5.0, 5.0) - pinched.clamp(-0.5, 0.5)).exp() as f64);

    let walk = Vec3::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyE, KeyCode::KeyQ),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    );
    // Slowly close by and fast from afar.
    let speed = (wanted.distance * 0.5).clamp(1.5, 60.0) * seconds as f64;
    wanted.walk(walk.normalize_or_zero().as_dvec3() * speed, &frame.0);

    shown.towards(wanted, 1.0 - (-14.0 * seconds as f64).exp());
    *eye = shown.eye(&frame.0);
    if let Some(sea) = &sea.0 {
        let water = sea.sample(eye.position.x, eye.position.z, frame.0.time).height;
        eye.position.y = eye.position.y.max(water + ABOVE_WATER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_sim::Named;

    fn frame() -> Frame {
        let value = Pose {
            position: DVec3::new(30.0, 1.0, -8.0),
            rotation: DQuat::from_rotation_y(2.0) * DQuat::from_rotation_z(0.1),
        };
        Frame { objects: vec![Named { name: "ship".into(), value }], ..Default::default() }
    }

    fn orbit(follow: Follow) -> Orbit {
        Orbit { follow, focus: DVec3::new(1.0, 2.0, -5.0), yaw: 0.4, pitch: -0.3, distance: 9.0, fov_deg: 50.0 }
    }

    #[test]
    fn it_looks_at_the_point_and_stays_level() {
        for follow in [Follow::World, Follow::FollowPosition("ship".into()), Follow::FollowPose("ship".into())] {
            let (orbit, frame) = (orbit(follow), frame());
            let eye = orbit.eye(&frame);
            let point = orbit.base(&frame).point_to_world(orbit.focus);
            assert!(((point - eye.position).normalize() - eye.rotation * DVec3::NEG_Z).length() < 1e-9);
            assert!((eye.rotation * DVec3::X).y.abs() < 1e-9);
            assert!(eye.position.y > point.y, "a negative pitch looks down");
        }
    }

    #[test]
    fn turning_the_head_doesnt_move_it() {
        let (mut orbit, frame) = (orbit(Follow::FollowPose("ship".into())), frame());
        let before = orbit.eye(&frame);
        orbit.look(Vec2::new(0.5, 0.2), &frame);
        let after = orbit.eye(&frame);
        assert!(before.position.distance(after.position) < 1e-9);
        assert!(before.rotation.angle_between(after.rotation) > 0.4);
    }

    #[test]
    fn walking_forward_goes_where_it_looks() {
        let (mut orbit, frame) = (orbit(Follow::FollowPose("ship".into())), frame());
        let before = orbit.eye(&frame);
        orbit.walk(DVec3::NEG_Z, &frame);
        let way = orbit.eye(&frame).position - before.position;
        let ahead = (before.rotation * DVec3::NEG_Z).with_y(0.0).normalize();
        assert!((way - ahead).length() < 1e-9, "{way}");
    }

    #[test]
    fn a_slow_machine_draws_less_and_settles() {
        let settle = |fps_at_full: f32| {
            let mut sharpness = Sharpness { now: 0.7, ..Default::default() };
            let mut seen = Vec::new();
            for _ in 0..4000 {
                let fps = (fps_at_full / (sharpness.now * sharpness.now)).min(60.0);
                sharpness.count(1.0 / fps, 28.0);
                seen.push(sharpness.now);
            }
            assert!(seen[2000..].iter().all(|now| *now == sharpness.now), "it keeps changing");
            sharpness.now
        };
        assert_eq!(settle(60.0), 1.0);
        assert_eq!(settle(0.5), DULLEST);
        let middle = settle(10.0);
        assert!((28.0..45.0).contains(&(10.0 / (middle * middle))), "{middle}");
    }
}
