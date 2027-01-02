//! A scenario in a window, for people. `cargo xtask view` runs this.

use crate::{
    ahead::Ahead,
    bench::Benchmark,
    bevy_plugins,
    cinema::{DrawnShare, MostDots, Rain},
    controls::{Controls, ControlsPlugin},
    engine_plugins,
    eyes::Eyes,
    heard::SeenFrom,
    look::Look,
    models::CameraCut,
    one_sky,
    options::{SceneOptions, cinema},
    orbit::OrbitPlugin,
    play::{PlayAgain, PlayPlugin, Until},
    saving::save,
    scene::*,
    show::{self, Tour},
    sort_lamps,
    surface::Wetness,
    water::{LooseWater, Moments, RaysFirst, SeaWork, WaterMirror},
};
use bevy::{
    ecs::system::NonSendMarker,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    math::DVec2,
    prelude::*,
    window::{
        CursorGrabMode, CursorOptions, MonitorSelection, PresentMode, PrimaryWindow, WindowMode, WindowPosition,
        WindowResolution,
    },
    winit::{WINIT_WINDOWS, WinitSettings},
};
use eng_core::{DQuat, DVec3};
use eng_sim::SimApi;
use std::path::PathBuf;

pub const CONTROLS: &str = "Tab: next camera of the scenario. Or fly: W A S D, Q E for down and up,
Shift for faster, scroll to change speed, hold the right mouse button to look around. Escape: quit.";

/// For whoever plays somebody.
pub const PLAYING: &str = "W A S D: walk. Mouse: look around. Space: jump. C: crouch. Escape: quit.";

pub struct ViewSettings {
    pub scene: SceneOptions,
    /// Start at this time and place, instead of at the first camera.
    pub start: Option<(f64, Eye)>,
    /// Seconds played before anything is shown, if `start` is not given. Playing again begins there too.
    pub from: f64,
    /// Begin with this camera of the scenario. A benchmark then measures no other.
    pub camera: Option<String>,
    pub benchmark: Option<Benchmark>,
    /// Look around with the mouse, see [`crate::orbit`].
    pub around: bool,
    /// A `*.tour.ron` for it, see [`crate::show`].
    pub tour: Option<PathBuf>,
    /// Play the simulation before each picture instead of beside it, see [`crate::ahead`]. Only to compare.
    pub in_line: bool,
    /// Open on the computer's own screen, even if another one is the main one. A benchmark always does.
    pub own_screen: bool,
    /// See [`MostDots`]. Always on in a plain window.
    pub capped: bool,
    /// Instead of looking on. Then it always plays in line.
    pub through: Option<Through>,
    /// The ears are where the picture is seen from, see [`crate::heard::Aloud`]. Then it always plays in line.
    pub ears: Option<SeenFrom>,
}

/// Seeing it as somebody in the scenario does.
pub enum Through {
    /// Somebody plays them, see [`crate::controls::Steered`].
    Play(Eyes, Controls),
    /// A replay so many seconds long.
    Replay(Eyes, f64),
}

/// The middle of the screen that is built into this computer, if it is on and known, and how many pixels one of its
/// steps has. Windows then open there and not on top of what someone does on a larger one beside it.
#[cfg(target_os = "macos")]
fn own_screen() -> Option<(DVec2, f64)> {
    use core_graphics::display::CGDisplay;
    let own = CGDisplay::active_displays().ok()?.into_iter().map(CGDisplay::new).find(CGDisplay::is_builtin)?;
    let place = own.bounds();
    // `winit` divides by the scale of the main screen, wherever the window goes.
    let scale = CGDisplay::main().display_mode().map_or(1.0, |mode| mode.pixel_width() as f64 / mode.width() as f64);
    let middle = DVec2::new(place.origin.x + place.size.width / 2.0, place.origin.y + place.size.height / 2.0);
    Some((middle, scale))
}

#[cfg(not(target_os = "macos"))]
fn own_screen() -> Option<(DVec2, f64)> {
    None
}

/// Takes the hidden window to a place and shows it there. macOS pulls every window that is made or shown elsewhere back
/// to the main screen, but not one that was moved while hidden.
#[derive(Resource)]
struct Goes {
    /// Its upper left corner, in pixels.
    place: IVec2,
    fills: bool,
}

/// The upper left corner for a window round a place.
fn corner_round(window: &Window, (middle, scale): (DVec2, f64)) -> IVec2 {
    let size = DVec2::new(window.width().into(), window.height().into());
    // With a scale of its own the window's size is in pixels already.
    let size = window.resolution.scale_factor_override().map_or(size, |own| size * f64::from(own) / scale);
    ((middle - size / 2.0) * scale).round().as_ivec2()
}

fn go(
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    goes: Res<Goes>,
    mut pictures: Local<u32>,
    mut exit: MessageWriter<AppExit>,
    // Only the main thread knows where a window really is.
    _: NonSendMarker,
) {
    let (entity, mut window) = window.into_inner();
    *pictures += 1;
    let is_there = || {
        let place = WINIT_WINDOWS.with_borrow(|all| all.get_window(entity)?.outer_position().ok());
        place.is_some_and(|place| (IVec2::new(place.x, place.y) - goes.place).abs().max_element() < 200)
    };
    match *pictures {
        2 => window.position = WindowPosition::At(goes.place),
        5 | 8 if !is_there() => {
            error!("the window doesn't go to the computer's own screen, so it stays closed");
            window.visible = false;
            exit.write(AppExit::error());
        }
        5 => window.visible = true,
        12 if goes.fills => window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        _ => {}
    }
}

/// Opens a window and plays `sim`, which was loaded from the scenario in `settings`.
pub fn view<S: SimApi + Send + 'static>(sim: S, settings: ViewSettings) -> Result<AppExit, String> {
    let ViewSettings {
        scene,
        start,
        from,
        camera,
        benchmark,
        around,
        tour,
        in_line,
        own_screen: own,
        capped,
        through,
        ears,
    } = settings;
    let path = &scene.scenario;
    let mut data = SceneData::new(&sim, path, scene.allow_stand_ins())?.take_out(&scene.without)?;
    if let Some(name) = camera {
        begin_with(&mut data.scenario.cameras, &name, benchmark.is_some())?;
    }
    data.report_stand_ins();
    let first = data.scenario.cameras.first().filter(|_| !around).map(|camera| camera.name.clone());
    let look = Look { light: scene.light.unwrap_or(sim.scenario().light), quality: scene.quality };
    let mut window = Window { title: format!("eng-view: {}", path.display()), ..default() };
    if benchmark.is_some() {
        // Real pixels, also on a high-density screen, and as many frames as the machine can draw.
        window.resolution = WindowResolution::new(1920, 1080).with_scale_factor_override(1.0);
        window.present_mode = PresentMode::AutoNoVsync;
        window.resizable = false;
    }
    let screen = if own || benchmark.is_some() { own_screen() } else { None };
    if let Some(pace) = benchmark.as_ref().and_then(|benchmark| benchmark.pace) {
        // Not the current screen: a window that isn't there yet has none.
        pace.set_up(&mut window, MonitorSelection::Primary);
    }
    let goes = screen.map(|screen| {
        window.visible = false;
        let fills = std::mem::replace(&mut window.mode, WindowMode::Windowed) != WindowMode::Windowed;
        Goes { place: corner_round(&window, screen), fills }
    });
    let plain = benchmark.is_none() && !around;
    let cinema = cinema(scene.look.as_deref(), path, sim.scenario(), look.light)?;
    let mut app = App::new();
    save(&mut app, &scene.saving);
    if let Some(cinema) = cinema {
        app.insert_resource(cinema);
    }
    app.add_plugins((
        bevy_plugins().set(WindowPlugin { primary_window: Some(window), ..default() }).set(one_sky(!scene.many_skies)),
        engine_plugins(&data),
    ))
    .add_systems(PreStartup, sort_lamps(!scene.no_card_clusters))
    .insert_resource(look)
    .insert_resource(Wetness(scene.wet))
    .insert_resource(Rain(scene.rain))
    .insert_resource(WaterMirror(scene.mirror))
    .insert_resource(LooseWater {
        wets_nothing: scene.loose_wets_nothing,
        ..LooseWater::default().as_before(&scene.loose_without)
    })
    .insert_resource(scene.overhead)
    .insert_resource(scene.indoor_light)
    .insert_resource(scene.last_steps)
    .insert_resource(SeaWork { rays: scene.sea_rays, coarse_shore: scene.coarse_shore, ..default() })
    .insert_resource(RaysFirst(scene.rays_first))
    .insert_resource(match scene.share {
        Some(share) => DrawnShare(share),
        None if benchmark.as_ref().is_none_or(|benchmark| benchmark.pace.is_some()) => DrawnShare::BUILT_UP,
        None => DrawnShare::default(),
    })
    .insert_resource(if plain || capped { MostDots::WINDOW } else { MostDots::default() })
    .insert_resource(Moments(3))
    .insert_resource(data);
    if let Some(goes) = goes {
        app.insert_resource(goes).add_systems(Update, go);
    }
    let time = start.map_or(from, |(time, _)| time);
    if around {
        if let Some(tour) = tour {
            app.insert_resource(Tour::load(&tour, &sim.scenario().cameras)?);
        }
        app.insert_resource(PlayAgain { scenario: path.clone(), from, now: false }).add_plugins(OrbitPlugin);
    } else {
        app.add_systems(Startup, |mut commands: Commands| {
            commands.spawn((SceneCamera, Camera3d::default()));
        });
    }
    match (start, first) {
        (Some((_, eye)), _) => {
            app.insert_resource(eye);
        }
        (None, Some(camera)) => {
            app.insert_resource(ActiveCamera(camera));
        }
        (None, None) => {}
    }
    let in_line = in_line || through.is_some() || ears.is_some();
    if let Some(ears) = ears {
        app.insert_resource(ears).add_systems(Update, listen.after(SceneSet::Camera));
    }
    if in_line {
        app.add_plugins(PlayPlugin::new(sim, time).map_err(|e| e.to_string())?);
    } else {
        app.add_plugins(PlayPlugin::of(Ahead::new(sim).player(), time).map_err(|e| e.to_string())?);
    }
    match benchmark {
        Some(mut benchmark) => {
            let motion = if scene.fake { "made-up motion, NO PHYSICS" } else { "real simulation" };
            // Only the file's name: a whole path can hold the name of whoever ran this.
            let name = path.file_name().unwrap_or_default().display();
            benchmark.scene = format!("{name}, {motion}");
            app.insert_resource(PlayAgain { scenario: path.clone(), from, now: false });
            app.insert_resource(WinitSettings::continuous()).add_plugins(benchmark);
        }
        None if around => println!("{}", show::KEYS.join("\n")),
        None if through.is_some() => {
            app.add_systems(Update, leave);
        }
        None => {
            println!("{CONTROLS}");
            app.add_systems(Update, (next_camera, fly).chain().before(SceneSet::Camera));
        }
    }
    match through {
        Some(Through::Play(eyes, controls)) => {
            println!("{PLAYING}");
            app.insert_resource(eyes).add_plugins(ControlsPlugin(controls)).add_systems(Update, hold_mouse);
        }
        Some(Through::Replay(eyes, seconds)) => {
            app.insert_resource(eyes).insert_resource(Until(seconds));
        }
        None => {}
    }
    #[cfg(feature = "dev")]
    app.register_type::<Eye>()
        .register_type::<ActiveCamera>()
        .add_plugins((crate::snapshot::SnapshotKey { scene: scene.clone() }, bevy::remote::RemotePlugin::default()));
    #[cfg(feature = "dev")]
    match crate::remote::RemoteServer::open(crate::remote::VIEW_PORT) {
        Ok(server) => {
            app.add_plugins(server);
        }
        // The window is still useful.
        Err(problem) => eprintln!("no remote access: {problem}"),
    }
    Ok(app.run())
}

fn listen(eye: Res<Eye>, ears: Res<SeenFrom>) {
    ears.set(*eye);
}

fn leave(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

/// While the window is the one in use, the mouse only turns the view.
fn hold_mouse(window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>) {
    let (window, mut cursor) = window.into_inner();
    let (shown, held) = match window.focused {
        true => (false, CursorGrabMode::Locked),
        false => (true, CursorGrabMode::None),
    };
    if cursor.visible != shown || cursor.grab_mode != held {
        (cursor.visible, cursor.grab_mode) = (shown, held);
    }
}

fn begin_with(cameras: &mut Vec<eng_sim::Camera>, name: &str, alone: bool) -> Result<(), String> {
    let Some(at) = cameras.iter().position(|camera| camera.name == name) else {
        let names: Vec<_> = cameras.iter().map(|camera| camera.name.as_str()).collect();
        return Err(format!("the scenario has no camera \"{name}\", only {}", names.join(", ")));
    };
    cameras[..=at].rotate_right(1);
    if alone {
        cameras.truncate(1);
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_round_the_middle_of_a_screen() {
        // A laptop below a larger screen, both with two pixels to a step.
        let screen = (DVec2::new(1000.0, 1700.0), 2.0);
        let mut window = Window { resolution: WindowResolution::new(1280, 720), ..default() };
        assert_eq!(corner_round(&window, screen), IVec2::new(720, 2680));
        window.resolution = WindowResolution::new(2560, 1440).with_scale_factor_override(1.0);
        assert_eq!(corner_round(&window, screen), IVec2::new(720, 2680));
    }
}
