//! Renders a scenario's shots to PNG without a window.

use crate::{
    EnginePlugins,
    scene::*,
    shaders::{DumpShaders, ShaderProblems, WatchShaders},
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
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
use eng_sim::{Shot, SimApi};
use serde::Serialize;
use std::{collections::VecDeque, path::PathBuf, sync::Mutex};

pub struct CaptureSettings {
    pub out: PathBuf,
    pub width: u32,
    pub height: u32,
    /// Also write our own shaders here, exactly as this machine used them.
    pub dump_shaders: Option<PathBuf>,
}

/// Written beside the pictures as `shots.json`. Task R1 adds triangles, draws and texture memory.
#[derive(Default, Serialize)]
struct Report {
    adapter: String,
    backend: String,
    device_type: String,
    shots: Vec<String>,
}

/// Frames drawn before a picture is taken, so new meshes and materials have reached the GPU.
const WARM_UP: u32 = 8;

enum Step {
    Next,
    WarmUp(u32),
    Waiting,
}

#[derive(Resource)]
struct Director<S: SimApi + Send + Sync + 'static> {
    /// A `Mutex` only so the simulation doesn't have to be `Sync`.
    sim: Mutex<S>,
    todo: VecDeque<Shot>,
    settings: CaptureSettings,
    target: Handle<Image>,
    step: Step,
    report: Report,
}

/// Plays `sim`, writes one PNG per shot in time order, and returns whether everything worked.
pub fn capture<S: SimApi + Send + Sync + 'static>(sim: S, settings: CaptureSettings) -> AppExit {
    if let Err(error) = std::fs::create_dir_all(&settings.out) {
        eprintln!("{}: {error}", settings.out.display());
        return AppExit::error();
    }
    let mut shots = sim.scenario().shots.clone();
    shots.sort_by(|a, b| a.at.total_cmp(&b.at));
    for shot in &shots {
        if !sim.scenario().cameras.iter().any(|c| c.name == shot.camera) {
            eprintln!("a shot uses camera `{}`, which the scenario doesn't define", shot.camera);
            return AppExit::error();
        }
    }
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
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
    app.insert_resource(SceneData::new(&sim))
        .insert_resource(CurrentFrame(sim.frame().clone()))
        .insert_resource(Director {
            sim: Mutex::new(sim),
            todo: shots.into(),
            settings,
            target: Handle::default(),
            step: Step::Next,
            report: Report::default(),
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

    println!("adapter: {} ({}, {:?})", adapter.name, adapter.backend, adapter.device_type);
    director.report.adapter = adapter.name.clone();
    director.report.backend = adapter.backend.to_string();
    director.report.device_type = format!("{:?}", adapter.device_type);
}

fn direct<S: SimApi + Send + Sync + 'static>(
    mut commands: Commands,
    mut director: ResMut<Director<S>>,
    mut frame: ResMut<CurrentFrame>,
    mut exit: MessageWriter<AppExit>,
    shaders: Res<ShaderProblems>,
) {
    let director = &mut *director;
    match director.step {
        Step::Next => {
            let Some(shot) = director.todo.front() else {
                let problems = shaders.list();
                if !problems.is_empty() {
                    eprintln!("the pictures can't be trusted:\n{}", problems.join("\n"));
                    exit.write(AppExit::error());
                    return;
                }
                let file = director.settings.out.join("shots.json");
                let text = serde_json::to_string_pretty(&director.report).expect("plain data");
                exit.write(report_result(&file, std::fs::write(&file, text)));
                return;
            };
            let sim = director.sim.get_mut().expect("nothing panics while holding this");
            while sim.frame().time < shot.at - DT / 2.0 {
                if let Err(error) = sim.step() {
                    eprintln!("simulation failed at {:.3} s: {error}", sim.frame().time);
                    exit.write(AppExit::error());
                    return;
                }
            }
            frame.0 = sim.frame().clone();
            commands.insert_resource(ActiveCamera(shot.camera.clone()));
            director.step = Step::WarmUp(WARM_UP);
        }
        Step::WarmUp(0) => {
            let shot = director.todo.pop_front().expect("checked in Next");
            let name = format!("{}_{:.2}s.png", shot.camera, shot.at);
            let file = director.settings.out.join(&name);
            director.report.shots.push(name);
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
        Step::WarmUp(left) => director.step = Step::WarmUp(left - 1),
        Step::Waiting => {}
    }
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
