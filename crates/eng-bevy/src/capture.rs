//! Renders a scenario's shots to PNG without a window.

use crate::{
    bevy_plugins,
    cinema::{Cinema, DrawnShare, LastSteps, OverheadLight, Rain},
    engine_plugins,
    eyes::Eyes,
    indoors::IndoorLight,
    look::{Look, Quality, Without},
    models::{Arrivals, CameraCut, SceneStatus},
    one_sky,
    options::cinema,
    play::{Player, Trails},
    saving::{Saving, save},
    scene::*,
    shaders::{DumpShaders, ShaderProblems, WatchShaders},
    sort_lamps,
    stats::{LastStats, Stats},
    surface::Wetness,
    water::{LooseWater, Newer, SeaWork, WaterMirror},
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{RenderTarget, visibility::RenderLayers},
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
use eng_sim::{Frame, Light, Shot, SimApi};
use serde::Serialize;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Set only what you need and add `..default()`, so that new settings don't break your code.
pub struct CaptureSettings {
    pub out: PathBuf,
    pub width: u32,
    pub height: u32,
    pub quality: Quality,
    /// Instead of the scenario's own light.
    pub light: Option<Light>,
    /// A `*.look.ron` instead of the scenario's own.
    pub look: Option<PathBuf>,
    /// Instead of the scenario's own shots.
    pub takes: Option<Vec<Take>>,
    /// 0 is dry, 1 streaming wet, see [`Wetness`].
    pub wetness: f32,
    /// See [`Rain`].
    pub rain: f32,
    /// See [`WaterMirror`].
    pub mirror: bool,
    pub loose_wets_nothing: bool,
    pub loose_without: Vec<Newer>,
    /// See [`DrawnShare`].
    pub share: f32,
    /// See [`SeaWork::rays`].
    pub sea_rays: bool,
    /// See [`SeaWork::coarse_shore`].
    pub coarse_shore: bool,
    /// See [`crate::one_sky`].
    pub many_skies: bool,
    /// See [`crate::sort_lamps`].
    pub no_card_clusters: bool,
    pub overhead: OverheadLight,
    pub indoor_light: IndoorLight,
    pub last_steps: LastSteps,
    pub saving: Vec<Saving>,
    /// Only this camera's shots. If it has none, one at the time of the first shot.
    pub camera: Option<String>,
    /// Look through these, whatever a picture says.
    pub eyes: Option<Eyes>,
    /// See [`SceneData::take_out`].
    pub without: Vec<String>,
    /// Draw a collision shape where a model file is missing, instead of failing.
    pub allow_stand_ins: bool,
    /// Then stay open and take pictures on request. See [`crate::studio`].
    #[cfg(feature = "dev")]
    pub studio: bool,
    /// Also write our own shaders here, exactly as this machine used them.
    pub dump_shaders: Option<PathBuf>,
}

impl Default for CaptureSettings {
    /// Pictures, 1280 x 720, of the scenario's own shots, in `out/shot`.
    fn default() -> Self {
        Self {
            out: "out/shot".into(),
            width: 1280,
            height: 720,
            quality: Quality::default(),
            light: None,
            look: None,
            takes: None,
            wetness: 0.0,
            rain: 0.0,
            mirror: false,
            loose_wets_nothing: false,
            loose_without: Vec::new(),
            share: 1.0,
            sea_rays: false,
            without: Vec::new(),
            coarse_shore: false,
            many_skies: false,
            no_card_clusters: false,
            overhead: OverheadLight::default(),
            indoor_light: IndoorLight::default(),
            last_steps: LastSteps::default(),
            saving: Vec::new(),
            camera: None,
            eyes: None,
            allow_stand_ins: false,
            #[cfg(feature = "dev")]
            studio: false,
            dump_shaders: None,
        }
    }
}

/// One picture to make.
#[derive(Clone, Debug)]
pub struct Take {
    pub at: f64,
    pub from: From,
    pub file: String,
}

impl Take {
    fn is_film(&self) -> bool {
        self.file.starts_with("film_")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum From {
    /// A camera of the scenario, by name.
    Camera(String),
    Eye(Eye),
    /// Those of [`CaptureSettings::eyes`].
    Eyes,
}

/// Every picture of a film that starts at `start`, `film_00000.png` onwards.
pub fn film(from: &From, fps: u32, start: f64, seconds: f64) -> Vec<Take> {
    (0..(seconds * fps as f64).round() as u32)
        .map(|i| Take { at: start + i as f64 / fps as f64, from: from.clone(), file: format!("film_{i:05}.png") })
        .collect()
}

/// Which code this library was built from, for `cargo xtask` to check. It belongs here and not in the
/// program: Cargo then builds the library again whenever the code is different.
const SOURCE: &str = match option_env!("ENG_SOURCE") {
    Some(source) => source,
    None => "",
};

/// Written beside the pictures as `shots.json`.
#[derive(Default, Serialize)]
pub(crate) struct Report {
    source: String,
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
    pub(crate) shots: Vec<Picture>,
}

/// Where the time went. Building the program isn't included.
#[derive(Clone, Copy, Default, Serialize)]
pub(crate) struct Seconds {
    start_up: f32,
    loading: f32,
    /// Includes simulating up to each shot, and compiling shaders.
    drawing: f32,
}

#[derive(Clone, Serialize)]
pub(crate) struct Picture {
    file: String,
    camera: String,
    time: f64,
    /// Frames of the lead-up that stood still, because the scenario hadn't begun yet. Then nothing can smear.
    #[serde(skip_serializing_if = "is_zero")]
    still_frames: u32,
    #[serde(flatten)]
    stats: Stats,
    over_budget: Vec<String>,
}

/// Frames drawn before a picture is taken, when the camera is new: the sky must light the scene first.
/// Measured: with 3 or more, pictures are identical. Before that, the first pictures of water are exact through any
/// lens, which would hide the errors of its mesh.
const WARM_UP: u32 = crate::water::SPYGLASS_FIRST + 4;
/// The same when only the view and the simulation have changed. Measured: 2 is enough.
const WARM_UP_NEXT: u32 = 2;

/// With smoothing over several frames, this many of them lead up to each shot, a simulation step apart, so that
/// everything really moves in the picture. Eight different ones make a full round of its pattern.
const RUN_UP: u32 = 32;

const LONGEST_LOAD: Duration = Duration::from_secs(120);

pub(crate) enum Step {
    Loading,
    Next,
    WarmUp(u32),
    /// For pictures that are being written.
    Waiting,
}

#[derive(Resource)]
pub(crate) struct Director<S: SimApi + Send + Sync + 'static> {
    /// A `Mutex` only so the simulation doesn't have to be `Sync`.
    pub(crate) player: Mutex<Player<S>>,
    /// When the current part of [`Seconds`] began.
    since: Instant,
    pub(crate) todo: VecDeque<Take>,
    /// Frames before each picture that the simulation keeps moving in.
    run_up: u32,
    /// What the last picture showed. `None` if the camera is new.
    pub(crate) last: Option<From>,
    settings: CaptureSettings,
    pub(crate) target: Handle<Image>,
    pub(crate) step: Step,
    /// Pictures being written. More than one only while filming.
    pub(crate) pending: u32,
    /// Why the last picture failed. Only the studio goes on after that.
    pub(crate) trouble: Option<String>,
    pub(crate) report: Report,
}

impl<S: SimApi + Send + Sync + 'static> Director<S> {
    /// From the beginning of `sim`, which is the same scenario loaded again.
    #[cfg(feature = "dev")]
    pub(crate) fn start_over(&mut self, sim: S) {
        self.player = Player::remembering(sim, RUN_UP as usize + 2).into();
    }

    /// The moment `lead` steps before the next picture, and where everything has been. `None` if the simulation failed, which
    /// has been dealt with. The trails reach to the newest step, also when an older moment is drawn. Whoever reads them skips
    /// what comes later.
    fn play_to(&mut self, lead: u32, hits: &mut Hits, exit: &mut MessageWriter<AppExit>) -> Option<(Frame, Trails)> {
        let at = self.todo.front()?.at - lead as f64 * DT;
        let player = self.player.get_mut().expect("nothing panics while holding this");
        let error = match player.play_to(at, hits) {
            Ok(frame) => return Some((frame, player.trails().clone())),
            Err(error) => error,
        };
        let problem = format!("simulation failed at {:.3} s: {error}", player.sim().frame().time);
        eprintln!("{problem}");
        if self.goes_on() {
            self.todo.clear();
            self.trouble = Some(problem);
            self.step = Step::Next;
        } else {
            exit.write(AppExit::error());
        }
        None
    }

    /// The studio survives a picture that fails.
    fn goes_on(&self) -> bool {
        #[cfg(feature = "dev")]
        return self.settings.studio;
        #[cfg(not(feature = "dev"))]
        false
    }
}

/// Plays `sim`, which was loaded from `path`, writes one PNG per shot in time order, and returns whether everything worked.
pub fn capture<S: SimApi + Send + Sync + 'static>(sim: S, path: &Path, settings: CaptureSettings) -> AppExit {
    if let Err(error) = std::fs::create_dir_all(&settings.out) {
        eprintln!("{}: {error}", settings.out.display());
        return AppExit::error();
    }
    let began = Instant::now();
    let data = SceneData::new(&sim, path, settings.allow_stand_ins);
    let data = match data.and_then(|data| data.take_out(&settings.without)) {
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
    let from_shot = |shot: &Shot| Take {
        at: shot.at,
        from: From::Camera(shot.camera.clone()),
        file: format!("{}_{:.2}s.png", shot.camera, shot.at),
    };
    let mut takes = settings.takes.clone().unwrap_or_else(|| shots.iter().map(from_shot).collect());
    takes.sort_by(|a, b| a.at.total_cmp(&b.at));
    for take in &takes {
        if let From::Camera(name) = &take.from
            && !sim.scenario().cameras.iter().any(|c| c.name == *name)
        {
            eprintln!("a shot uses camera `{name}`, which the scenario doesn't define");
            return AppExit::error();
        }
    }
    data.report_stand_ins();
    let mut app = App::new();
    app.add_plugins((
        bevy_plugins()
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..one_sky(!settings.many_skies) })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO),
        engine_plugins(&data),
        WatchShaders,
    ))
    .add_systems(PreStartup, sort_lamps(!settings.no_card_clusters));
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
    let report = Report {
        sky: cinema.as_ref().map(Cinema::sky_name),
        source: SOURCE.into(),
        stand_ins: data.stand_ins.clone(),
        quality: format!("{:?}", look.quality),
        light: format!("{:?}", look.light),
        ..Report::default()
    };
    if let Some(cinema) = cinema {
        app.insert_resource(cinema);
    }
    #[cfg(feature = "dev")]
    if settings.studio {
        let server = match crate::studio::reserve() {
            Ok(server) => server,
            Err(problem) => {
                eprintln!("the studio can't open: {problem}");
                return AppExit::error();
            }
        };
        app.add_plugins((crate::studio::Studio::<S>::new(path), server));
    }
    save(&mut app, &settings.saving);
    if let Some(eyes) = settings.eyes.clone() {
        app.insert_resource(eyes);
    }
    app.insert_resource(data)
        .insert_resource(look)
        .insert_resource(Wetness(settings.wetness))
        .insert_resource(Rain(settings.rain))
        .insert_resource(WaterMirror(settings.mirror))
        .insert_resource(LooseWater {
            wets_nothing: settings.loose_wets_nothing,
            ..LooseWater::default().as_before(&settings.loose_without)
        })
        .insert_resource(DrawnShare(settings.share))
        .insert_resource(settings.overhead)
        // A picture that is kept waits until the light is right.
        .insert_resource(match settings.indoor_light {
            IndoorLight::Off => IndoorLight::Off,
            _ => IndoorLight::Waiting,
        })
        .insert_resource(settings.last_steps)
        .insert_resource(SeaWork { rays: settings.sea_rays, coarse_shore: settings.coarse_shore, ..default() })
        .insert_resource(CurrentFrame(sim.frame().clone()))
        .insert_resource(Director {
            // The lead-up to a picture may start before the picture before it was taken.
            player: Mutex::new(Player::remembering(sim, RUN_UP as usize + 2)),
            since: began,
            todo: takes.into(),
            run_up: 0,
            last: None,
            settings,
            target: Handle::default(),
            step: Step::Loading,
            pending: 0,
            trouble: None,
            report,
        })
        .add_systems(Startup, setup::<S>)
        .add_systems(Update, direct::<S>.before(SceneSet::Camera))
        .run()
}

/// A camera that draws into a picture of this size.
pub(crate) fn spawn_camera(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    width: u32,
    height: u32,
    layers: RenderLayers,
) -> Handle<Image> {
    let mut image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    commands.spawn((SceneCamera, Camera3d::default(), RenderTarget::Image(target.clone().into()), layers));
    target
}

fn setup<S: SimApi + Send + Sync + 'static>(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut director: ResMut<Director<S>>,
    adapter: Res<RenderAdapterInfo>,
) {
    let (width, height) = (director.settings.width, director.settings.height);
    director.target = spawn_camera(&mut commands, &mut images, width, height, RenderLayers::default());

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
    mut eye: ResMut<Eye>,
    mut cut: ResMut<CameraCut>,
    mut count: ResMut<FrameCount>,
    (cinema, look, without): (Option<Res<Cinema>>, Res<Look>, Res<Without>),
    trails: Option<Res<Trails>>,
    shaders: Res<ShaderProblems>,
    (status, arrivals): (Res<SceneStatus>, Res<Arrivals>),
    stats: Res<LastStats>,
) {
    let director = &mut *director;
    let problem = match &*status {
        SceneStatus::Ready if arrivals.waiting => return,
        SceneStatus::Ready => arrivals.problem.clone(),
        SceneStatus::Failed(problem) => Some(problem.clone()),
        // Later on, only another sky can still be loading, for as long as its files are being read.
        SceneStatus::Loading if !matches!(director.step, Step::Loading) => return,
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
            let Some(take) = director.todo.front() else {
                if director.pending > 0 {
                    return;
                }
                #[cfg(feature = "dev")]
                if director.settings.studio {
                    return;
                }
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
            let new_camera = director.last.is_none();
            let filming = take.is_film() && director.last.as_ref() == Some(&take.from);
            let frames = cinema.as_ref().is_some_and(|c| c.collects_frames(&look, &without));
            director.run_up = if frames { RUN_UP } else { 0 };
            let lead = if filming { 0 } else { director.run_up };
            let Some((now, trails)) = director.play_to(lead, &mut hits, &mut exit) else { return };
            frame.0 = now;
            commands.insert_resource(trails);
            let take = director.todo.front().expect("checked above");
            match &take.from {
                From::Camera(name) => commands.insert_resource(ActiveCamera(name.clone())),
                From::Eye(fixed) => {
                    commands.remove_resource::<ActiveCamera>();
                    *eye = *fixed;
                }
                From::Eyes => commands.remove_resource::<ActiveCamera>(),
            }
            director.last = Some(take.from.clone());
            if !filming {
                cut.0 = true;
                director.step = Step::WarmUp(lead + if new_camera { WARM_UP } else { WARM_UP_NEXT });
                return;
            }
            // Only the simulation has moved on, so this very frame can be the next picture.
        }
        Step::WarmUp(left) if left < director.run_up => {
            let Some((now, trails)) = director.play_to(left, &mut hits, &mut exit) else { return };
            frame.0 = now;
            commands.insert_resource(trails);
            if left + 1 == director.run_up {
                // From here on every picture must get the same frames, whatever was drawn before it. Smoothing,
                // shadows and occlusion pick their pattern by the count.
                count.0 = 0;
                cut.0 = true;
            }
            if left > 0 {
                director.step = Step::WarmUp(left - 1);
                return;
            }
            // Taken while everything still moves.
        }
        Step::WarmUp(0) => {}
        Step::WarmUp(left) => {
            director.step = Step::WarmUp(left - 1);
            return;
        }
        Step::Waiting => return,
    }

    let take = director.todo.pop_front().expect("checked in Next");
    let file = director.settings.out.join(&take.file);
    let stats = stats.get();
    if let Some(pieces) = trails.as_ref().map(|trails| trails.3.pieces()).filter(|pieces| *pieces > 0) {
        println!("{}: {:.2} s, {pieces} pieces of loose water", take.file, frame.0.time);
    }
    director.report.shots.push(Picture {
        file: take.file,
        camera: match take.from {
            From::Camera(name) => name,
            From::Eye(_) => "free".into(),
            From::Eyes => "eyes".into(),
        },
        time: frame.0.time,
        still_frames: director.run_up.saturating_sub((frame.0.time / DT).round() as u32),
        over_budget: stats.over_budget(director.settings.quality),
        stats,
    });
    director.pending += 1;
    director.step = if director.todo.front().is_some_and(|next| next.is_film()) { Step::Next } else { Step::Waiting };
    commands.spawn(Screenshot::image(director.target.clone())).observe(
        move |captured: On<ScreenshotCaptured>, mut director: ResMut<Director<S>>, mut exit: MessageWriter<AppExit>| {
            let saved = match captured.image.clone().try_into_dynamic() {
                Ok(image) => image.to_rgb8().save(&file).map_err(std::io::Error::other),
                Err(error) => Err(std::io::Error::other(error.to_string())),
            };
            let problem = saved.as_ref().err().map(|error| format!("{}: {error}", file.display()));
            let exit_code = report_result(&file, saved);
            if exit_code != AppExit::Success && !director.goes_on() {
                exit.write(exit_code);
                return;
            }
            director.trouble = problem;
            director.pending -= 1;
            if director.pending == 0 && matches!(director.step, Step::Waiting) {
                director.step = Step::Next;
            }
        },
    );
}

fn is_zero(count: &u32) -> bool {
    *count == 0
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
