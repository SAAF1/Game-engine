//! Renders a scenario's shots to PNG without a window.

use crate::{
    EnginePlugins, bevy_plugins,
    cinema::Cinema,
    look::{Look, Quality},
    models::{CameraCut, SceneStatus},
    options::cinema,
    play::Player,
    scene::*,
    shaders::{DumpShaders, ShaderProblems, WatchShaders},
    stats::{LastStats, Stats},
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    diagnostic::FrameCount,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        renderer::RenderAdapterInfo,
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_core::DT;
use eng_sim::{Light, Shot, SimApi};
use serde::Serialize;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct CaptureSettings {
    pub out: PathBuf,
    pub width: u32,
    pub height: u32,
    pub quality: Quality,
    /// Instead of the scenario's own light.
    pub light: Option<Light>,
    /// A `*.look.ron` instead of the scenario's own.
    pub look: Option<PathBuf>,
    /// Only this camera's shots. If it has none, one at the time of the first shot.
    pub camera: Option<String>,
    /// Draw a collision shape where a model file is missing, instead of failing.
    pub allow_stand_ins: bool,
    /// Also write our own shaders here, exactly as this machine used them.
    pub dump_shaders: Option<PathBuf>,
}

/// Written beside the pictures as `shots.json`.
#[derive(Default, Serialize)]
struct Report {
    adapter: String,
    backend: String,
    device_type: String,
    quality: String,
    light: String,
    /// The scanned sky, if the scene is filmed with one.
    #[serde(skip_serializing_if = "Option::is_none")]
    sky: Option<String>,
    /// Objects drawn as their collision shape, because their model file is missing.
    stand_ins: Vec<String>,
    seconds: Seconds,
    shots: Vec<Picture>,
}

/// Where the time went. Building the program isn't included.
#[derive(Clone, Copy, Default, Serialize)]
struct Seconds {
    start_up: f32,
    loading: f32,
    /// Includes simulating up to each shot, and compiling shaders.
    drawing: f32,
}

#[derive(Serialize)]
struct Picture {
    file: String,
    camera: String,
    time: f64,
    #[serde(flatten)]
    stats: Stats,
}

/// Frames drawn after everything has loaded, so it has reached the GPU and the sky has lit the scene.
const WARM_UP: u32 = 8;

/// With smoothing over several frames, this many of them lead up to each shot, a simulation step apart, so that
/// everything really moves in the picture. Eight different ones make a full round of its pattern.
const RUN_UP: u32 = 32;

const LONGEST_LOAD: Duration = Duration::from_secs(120);

enum Step {
    Loading,
    Next,
    WarmUp(u32),
    Waiting,
}

#[derive(Resource)]
struct Director<S: SimApi + Send + Sync + 'static> {
    /// A `Mutex` only so the simulation doesn't have to be `Sync`.
    player: Mutex<Player<S>>,
    /// When the current part of [`Seconds`] began.
    since: Instant,
    todo: VecDeque<Shot>,
    /// Frames before each shot that the simulation keeps moving in.
    run_up: u32,
    settings: CaptureSettings,
    target: Handle<Image>,
    step: Step,
    report: Report,
}

/// Plays `sim`, which was loaded from `path`, writes one PNG per shot in time order, and returns whether everything worked.
pub fn capture<S: SimApi + Send + Sync + 'static>(sim: S, path: &Path, settings: CaptureSettings) -> AppExit {
    if let Err(error) = std::fs::create_dir_all(&settings.out) {
        eprintln!("{}: {error}", settings.out.display());
        return AppExit::error();
    }
    let began = Instant::now();
    let data = match SceneData::new(&sim, path, settings.allow_stand_ins) {
        Ok(data) => data,
        Err(problem) => {
            eprintln!("the scene can't be drawn: {problem}");
            return AppExit::error();
        }
    };
    let mut shots = sim.scenario().shots.clone();
    shots.sort_by(|a, b| a.at.total_cmp(&b.at));
    if let Some(camera) = &settings.camera {
        let first = shots.first().map_or(0.0, |shot| shot.at);
        shots.retain(|shot| shot.camera == *camera);
        if shots.is_empty() {
            shots.push(Shot { at: first, camera: camera.clone() });
        }
    }
    for shot in &shots {
        if !sim.scenario().cameras.iter().any(|c| c.name == shot.camera) {
            eprintln!("a shot uses camera `{}`, which the scenario doesn't define", shot.camera);
            return AppExit::error();
        }
    }
    data.report_stand_ins();
    let mut app = App::new();
    app.add_plugins((
        bevy_plugins()
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO),
        EnginePlugins,
        WatchShaders,
    ));
    if let Some(folder) = &settings.dump_shaders {
        app.add_plugins(DumpShaders(folder.clone()));
    }
    let look = Look { light: settings.light.unwrap_or(sim.scenario().light), quality: settings.quality };
    let cinema = match cinema(settings.look.as_deref(), path, sim.scenario(), look.light) {
        Ok(cinema) => cinema,
        Err(problem) => {
            eprintln!("{problem}");
            return AppExit::error();
        }
    };
    let run_up = if cinema.as_ref().is_some_and(|c| c.collects_frames(&look)) { RUN_UP } else { 0 };
    let report = Report {
        sky: cinema.as_ref().map(Cinema::sky_name),
        stand_ins: data.stand_ins.clone(),
        quality: format!("{:?}", look.quality),
        light: format!("{:?}", look.light),
        ..Report::default()
    };
    if let Some(cinema) = cinema {
        app.insert_resource(cinema);
    }
    app.insert_resource(data)
        .insert_resource(look)
        .insert_resource(CurrentFrame(sim.frame().clone()))
        .insert_resource(Director {
            player: Mutex::new(Player::new(sim)),
            since: began,
            todo: shots.into(),
            run_up,
            settings,
            target: Handle::default(),
            step: Step::Loading,
            report,
        })
        .add_systems(Startup, setup::<S>)
        .add_systems(Update, direct::<S>.before(SceneSet::Camera))
        .run()
}

fn setup<S: SimApi + Send + Sync + 'static>(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut director: ResMut<Director<S>>,
    adapter: Res<RenderAdapterInfo>,
) {
    let (width, height) = (director.settings.width, director.settings.height);
    let mut image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    director.target = images.add(image);
    commands.spawn((SceneCamera, Camera3d::default(), RenderTarget::Image(director.target.clone().into())));

    director.report.seconds.start_up = lap(&mut director.since);
    println!("adapter: {} ({}, {:?})", adapter.name, adapter.backend, adapter.device_type);
    director.report.adapter = adapter.name.clone();
    director.report.backend = adapter.backend.to_string();
    director.report.device_type = format!("{:?}", adapter.device_type);
}

#[allow(clippy::too_many_arguments)]
fn direct<S: SimApi + Send + Sync + 'static>(
    mut commands: Commands,
    mut director: ResMut<Director<S>>,
    mut frame: ResMut<CurrentFrame>,
    mut exit: MessageWriter<AppExit>,
    mut hits: ResMut<Hits>,
    mut cut: ResMut<CameraCut>,
    mut count: ResMut<FrameCount>,
    shaders: Res<ShaderProblems>,
    status: Res<SceneStatus>,
    stats: Res<LastStats>,
) {
    let director = &mut *director;
    let problem = match &*status {
        SceneStatus::Ready => None,
        SceneStatus::Failed(problem) => Some(problem.clone()),
        SceneStatus::Loading if director.since.elapsed() < LONGEST_LOAD => return,
        SceneStatus::Loading => Some(format!("still loading after {} s", LONGEST_LOAD.as_secs())),
    };
    if let Some(problem) = problem {
        eprintln!("the scene can't be drawn: {problem}");
        exit.write(AppExit::error());
        return;
    }
    if let Step::Loading = director.step {
        director.report.seconds.loading = lap(&mut director.since);
        director.step = Step::Next;
    }
    match director.step {
        Step::Loading => {}
        Step::Next => {
            let Some(shot) = director.todo.front() else {
                let problems = shaders.list();
                if !problems.is_empty() {
                    eprintln!("the pictures can't be trusted:\n{}", problems.join("\n"));
                    exit.write(AppExit::error());
                    return;
                }
                let seconds = &mut director.report.seconds;
                seconds.drawing = lap(&mut director.since);
                let Seconds { start_up, loading, drawing } = *seconds;
                println!("seconds: start-up {start_up:.1}, loading {loading:.1}, drawing {drawing:.1}");
                let file = director.settings.out.join("shots.json");
                let text = serde_json::to_string_pretty(&director.report).expect("plain data");
                exit.write(report_result(&file, std::fs::write(&file, text)));
                return;
            };
            let player = director.player.get_mut().expect("nothing panics while holding this");
            let start = shot.at - director.run_up as f64 * DT;
            if let Err(error) = player.run_to(start, &mut hits) {
                eprintln!("simulation failed at {:.3} s: {error}", player.sim().frame().time);
                exit.write(AppExit::error());
                return;
            }
            frame.0 = player.between(1.0);
            cut.0 = true;
            commands.insert_resource(ActiveCamera(shot.camera.clone()));
            if director.run_up > 0 {
                // Smoothing, shadows and occlusion pick their pattern by this. Loading takes a different number of
                // frames every time.
                count.0 = 0;
            }
            director.step = Step::WarmUp(WARM_UP + director.run_up);
        }
        Step::WarmUp(0) => {
            let shot = director.todo.pop_front().expect("checked in Next");
            let name = format!("{}_{:.2}s.png", shot.camera, shot.at);
            let file = director.settings.out.join(&name);
            director.report.shots.push(Picture {
                file: name,
                camera: shot.camera,
                time: frame.0.time,
                stats: stats.get(),
            });
            director.step = Step::Waiting;
            commands.spawn(Screenshot::image(director.target.clone())).observe(
                move |captured: On<ScreenshotCaptured>,
                      mut director: ResMut<Director<S>>,
                      mut exit: MessageWriter<AppExit>| {
                    let saved = match captured.image.clone().try_into_dynamic() {
                        Ok(image) => image.to_rgb8().save(&file).map_err(std::io::Error::other),
                        Err(error) => Err(std::io::Error::other(error.to_string())),
                    };
                    match report_result(&file, saved) {
                        AppExit::Success => director.step = Step::Next,
                        failed => {
                            exit.write(failed);
                        }
                    }
                },
            );
        }
        Step::WarmUp(left) => {
            director.step = Step::WarmUp(left - 1);
            if left <= director.run_up {
                let shot = director.todo.front().expect("checked in Next");
                let time = shot.at - (left - 1) as f64 * DT;
                let player = director.player.get_mut().expect("nothing panics while holding this");
                if let Err(error) = player.run_to(time, &mut hits) {
                    eprintln!("simulation failed at {:.3} s: {error}", player.sim().frame().time);
                    exit.write(AppExit::error());
                    return;
                }
                frame.0 = player.between(1.0);
            }
        }
        Step::Waiting => {}
    }
}

/// Seconds since `since`, which starts again.
fn lap(since: &mut Instant) -> f32 {
    std::mem::replace(since, Instant::now()).elapsed().as_secs_f32()
}

fn report_result(file: &std::path::Path, result: std::io::Result<()>) -> AppExit {
    match result {
        Ok(()) => {
            println!("wrote {}", file.display());
            AppExit::Success
        }
        Err(error) => {
            eprintln!("{}: {error}", file.display());
            AppExit::error()
        }
    }
}
