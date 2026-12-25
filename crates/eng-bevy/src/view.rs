//! A scenario in a window, for people. `cargo xtask view` runs this.

use crate::{
    EnginePlugins, bevy_plugins,
    look::{Look, Quality},
    models::CameraCut,
    options::cinema,
    play::PlayPlugin,
    scene::*,
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use eng_core::{DQuat, DVec3};
use eng_sim::{Light, SimApi};
use std::path::Path;

pub const CONTROLS: &str = "Tab: next camera of the scenario. Or fly: W A S D, Q E for down and up,
Shift for faster, scroll to change speed, hold the right mouse button to look around. Escape: quit.";

/// Opens a window and plays `sim`, which was loaded from `path`.
pub fn view<S: SimApi + Send + 'static>(
    sim: S,
    path: &Path,
    quality: Quality,
    light: Option<Light>,
    allow_stand_ins: bool,
    film: Option<&Path>,
) -> AppExit {
    let data = match SceneData::new(&sim, path, allow_stand_ins) {
        Ok(data) => data,
        Err(problem) => {
            eprintln!("the scene can't be drawn: {problem}");
            return AppExit::error();
        }
    };
    println!("{CONTROLS}");
    data.report_stand_ins();
    let look = Look { light: light.unwrap_or(sim.scenario().light), quality };
    let cinema = match cinema(film, path, sim.scenario(), look.light) {
        Ok(cinema) => cinema,
        Err(problem) => {
            eprintln!("{problem}");
            return AppExit::error();
        }
    };
    let mut app = App::new();
    if let Some(cinema) = cinema {
        app.insert_resource(cinema);
    }
    let window = Window { title: format!("eng-view: {}", path.display()), ..default() };
    app.add_plugins((bevy_plugins().set(WindowPlugin { primary_window: Some(window), ..default() }), EnginePlugins))
        .insert_resource(look)
        .insert_resource(data);
    if let Some(camera) = sim.scenario().cameras.first() {
        app.insert_resource(ActiveCamera(camera.name.clone()));
    }
    app.add_plugins(PlayPlugin::new(sim))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((SceneCamera, Camera3d::default()));
        })
        .add_systems(Update, (next_camera, fly).chain().before(SceneSet::Camera))
        .run()
}

fn next_camera(
    keys: Res<ButtonInput<KeyCode>>,
    data: Res<SceneData>,
    active: Option<Res<ActiveCamera>>,
    mut last: Local<usize>,
    mut cut: ResMut<CameraCut>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    let cameras = &data.scenario.cameras;
    if keys.just_pressed(KeyCode::Tab) && !cameras.is_empty() {
        // After flying, Tab returns to the camera that was left.
        *last = if active.is_some() { (*last + 1) % cameras.len() } else { *last };
        cut.0 = true;
        commands.insert_resource(ActiveCamera(cameras[*last].name.clone()));
    }
}

#[allow(clippy::too_many_arguments)]
fn fly(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    active: Option<Res<ActiveCamera>>,
    mut eye: ResMut<Eye>,
    mut speed: Local<Option<f64>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let speed = speed.get_or_insert(12.0);
    *speed = (*speed * 1.15f64.powf(scroll.delta.y.clamp(-1.0, 1.0) as f64)).clamp(0.5, 500.0);

    let looking = buttons.pressed(MouseButton::Right);
    cursor.visible = !looking;
    cursor.grab_mode = if looking { CursorGrabMode::Locked } else { CursorGrabMode::None };

    let axis = |plus, minus| keys.pressed(plus) as i8 as f64 - keys.pressed(minus) as i8 as f64;
    let walk = DVec3::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyE, KeyCode::KeyQ),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    );
    let turn = if looking { mouse.delta } else { Vec2::ZERO };
    if walk == DVec3::ZERO && turn == Vec2::ZERO {
        return;
    }
    if active.is_some() {
        commands.remove_resource::<ActiveCamera>();
    }
    let (yaw, pitch, _) = eye.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw - turn.x as f64 * 0.003;
    let pitch = (pitch - turn.y as f64 * 0.003).clamp(-1.55, 1.55);
    eye.rotation = DQuat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    let faster = if keys.pressed(KeyCode::ShiftLeft) { 5.0 } else { 1.0 };
    let step = eye.rotation * walk.with_y(0.0) + DVec3::Y * walk.y;
    eye.position += step.normalize_or_zero() * *speed * faster * time.delta_secs_f64();
}
