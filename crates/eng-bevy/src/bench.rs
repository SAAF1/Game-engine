//! The fixed benchmark: every camera of a scenario for a few seconds, then one of them again with some things
//! changed, see [`extra`]. Ends with a text report to paste in chat.

pub mod bigger;
mod extra;
pub mod loose;
mod memory;
pub mod pace;
mod slow;

use crate::{
    gputime::{Faults, GpuTimePlugin, GpuTimes, PARTS, Times},
    look::{Look, Quality},
    models::{Arrivals, SceneStatus},
    scene::{ActiveCamera, SceneCamera, SceneData, SceneSet},
    shaders::{ShaderProblems, WatchShaders},
    stats::{LastStats, MainThread, RenderThread, Stats},
    surface::Made,
    water::SeaDrawn,
};
use bevy::{
    camera::{
        RenderTarget,
        visibility::{NoFrustumCulling, RenderLayers},
    },
    diagnostic::{DiagnosticsStore, SystemInfo},
    image::{CompressedImageFormatSupport, CompressedImageFormats},
    light::{DirectionalLightShadowMap, NotShadowCaster},
    platform::time::Instant,
    prelude::*,
    render::{
        RenderApp,
        diagnostic::RenderDiagnosticsPlugin,
        renderer::{RenderAdapterInfo, RenderDevice, RenderGraph, RenderGraphSystems},
        view::ExtractedWindow,
    },
    time::Real,
    window::{Monitor, OnMonitor, PrimaryWindow, WindowOccluded},
};
use clap::ValueEnum;
use pace::Pace;
use std::{
    collections::BTreeMap,
    fmt::Write,
    fs::{File, TryLockError},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

/// A camera is measured after this long without a [`HITCH`], so that shaders and textures are ready.
const SETTLE: f32 = 2.0;
/// Seconds. A Mac preparing its shaders was seen to take nine for one frame.
const HITCH: f32 = 0.1;
/// Seconds without any new picture after which the window must be hidden, even if the system doesn't say so.
const NO_PICTURES: f32 = 2.0;
/// A camera starts over at most this often, then it is left out. Some machine might say "hidden" for ever.
const MOST_RESTARTS: usize = 5;
/// Seconds the window may be hidden before anyone is told.
const TELL_HIDDEN: f32 = 3.0;
/// Give up if nobody brings the window back.
const LONGEST_HIDDEN: f32 = 60.0;
/// Slow machines never get there, so don't wait longer than this.
const LONGEST_SETTLE: f32 = 20.0;
/// Bevy leaves things out of the picture until their shaders are prepared. After this long the times are worthless.
const LONGEST_SHADERS: f32 = 60.0;
/// Bevy only asks for new shaders while it draws. A slow machine's first pictures after a change can lack things and
/// nothing says so yet.
const FEWEST_BEFORE: usize = 10;
/// One slow frame says little about whether the window is hidden, so none counts for more than this.
const LONGEST_FRAME: f32 = 0.25;
/// How long the window may take to close after the report is saved.
const LONGEST_GOODBYE: Duration = Duration::from_secs(10);
/// How long the graphics card's work is timed, with the sea and again without it.
const PARTS_SECONDS: f32 = 3.0;
const PARTS_SETTLE: f32 = 0.5;
/// Slow machines get more time to finish this many pictures.
const FEWEST_PICTURES: usize = 5;
const LONGEST_PARTS: f32 = 15.0;

/// What makes a full-size picture from a smaller one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Upscaler {
    #[default]
    Off,
    /// Apple's. Not built in yet, so asking for it fails.
    Metalfx,
}

/// Instead of every camera: one of them with everything on, and then without one thing at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Costs {
    pub size: (u32, u32),
    /// Rounds go on until this time is over. There is always one.
    pub minutes: f32,
    /// Words with commas between them: only the lines that hold one of them. Empty for all.
    pub only: &'static str,
    /// Instead of those lines, one part of the test for a real graphics card.
    pub part: Option<Part>,
}

/// The test for a real graphics card, so that each part can be stopped without losing the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Part {
    /// What each of the newest savings brings.
    A,
    /// Where the time goes.
    B,
    /// Shadows, split up.
    C,
    /// How much fits into the picture.
    D,
    /// Cheaper shadows that could become the normal way.
    E,
    /// Cheaper work for each pixel that could become the normal way.
    F,
    /// The sea near a beach: the open water and what the ground shows through, each by itself.
    G,
    /// What keeps the processor busy.
    H,
    /// What following a ray to the sea for each pixel costs.
    J,
    /// The same, only the most important lines.
    K,
    /// The sea as a mesh, without one piece of its light at a time.
    L,
    /// The sea as a mesh, taking away one piece after another until nothing is left.
    M,
    /// What is done to the finished picture, one thing left out at a time.
    N,
    /// The rest of [`Part::N`]: other ways to join the pictures, and all of it left out.
    S,
    /// The points and triangles of the sea's mesh.
    O,
    /// One ship drawn so small that pixels cost next to nothing. What is left is triangles, draws and passes.
    P,
    /// One ship's picture without some of what its pixels cost.
    Q,
    /// The newest savings, taken back one at a time.
    R,
    /// The savings of 28 December 2026, taken back one at a time, and some that aren't the normal way.
    X,
    /// What cheap far men would save at most, in a battle.
    Far,
    /// Building the finished picture: what the rain and the joining cost.
    T,
    /// What grows while a sea throws itself at a ship: a line at a time, as often as the time allows.
    U,
    /// The loose water aboard, in the real scene. Without it, what is guessed to lie aboard comes back.
    I,
    /// Draws what [`Part::N`] does once and measures nothing. For many starts in a row, to see whether the card hangs.
    W,
    /// The same with shadow maps for the light from above and each last step by itself.
    V,
    /// No window and no graphics card: loose water on the processor, by itself and in the scenario, see [`loose`].
    Y,
    /// No scene and no window: 10,000 and 15,000 pieces of water drawn as beads joined to one skin, each pass by
    /// itself. See [`crate::water::beads::timing`].
    Z,
    /// What smoke costs, in a scenario that has some.
    Smoke,
    /// What light for rooms costs, in a scenario that has some.
    Rooms,
    /// Everything that light does in the air and in rooms, one thing left out at a time.
    Air,
}

/// Rounds of a [`Part`].
const ROUNDS: usize = 3;

impl Costs {
    /// How many lines there are, without the first.
    pub fn count(self) -> usize {
        extra::cost_count(self)
    }

    /// Whether the scene goes back to its beginning before the next line, so that a line is measured at the same moment in
    /// every round and by every program. Never in the part that looks for what grows.
    fn begins_a_round<T>(&self, rounds: &[(usize, T)]) -> bool {
        let changes = rounds.iter().filter(|(change, _)| *change > 0).count();
        match rounds {
            [] => true,
            [.., (1.., _), (0, _)] => self.part != Some(Part::U) && changes % self.count().max(1) == 0,
            _ => false,
        }
    }

    /// `rounds` are the changes measured so far, 0 for none.
    fn done<T>(&self, rounds: &[(usize, T)], running: f32) -> bool {
        let most = self.count();
        let changes = rounds.iter().filter(|(change, _)| *change > 0).count();
        let whole = changes >= most && rounds.last().is_some_and(|(change, _)| *change == 0);
        let over = running >= self.minutes * 60.0;
        match self.part {
            // Also in the middle of a round: what is missing says so.
            Some(part) => {
                let enough = part != Part::U && changes >= most * ROUNDS;
                rounds.last().is_some_and(|(change, _)| *change == 0) && (over || enough)
            }
            None => whole && over,
        }
    }
}

pub struct Benchmark {
    pub report: PathBuf,
    /// How long whole frames are timed, per camera.
    pub seconds: f32,
    pub upscaler: Upscaler,
    pub costs: Option<Costs>,
    /// Instead, only how evenly pictures follow each other.
    pub pace: Option<Pace>,
    /// What is played, for the report.
    pub scene: String,
}

/// The stretches of time each camera gets.
#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    /// Whole frames, with nothing extra going on.
    #[default]
    Frames,
    /// The graphics card's work, part by part.
    Parts,
    /// The same without the sea. The difference is what the sea costs.
    WithoutSea,
}

/// Instead of the times of a camera that started over too often.
const GAVE_UP: &str = "ERROR, NOT MEASURED: the window kept disappearing or changing its size";

#[derive(Default)]
struct Measured {
    camera: String,
    gave_up: bool,
    /// Milliseconds.
    frames: Vec<f32>,
    parts: Times,
    without_sea: Times,
    faults: Faults,
    /// Whether the card says it has a timer.
    timer: bool,
    /// The same pictures with what they were busy with, only with a [`Pace`].
    pictures: Vec<slow::Picture>,
    /// Seconds in which this window wasn't the active one.
    unfocused: f32,
    /// Things that make the times less certain.
    notes: Vec<String>,
    stats: Stats,
    /// What Bevy times, by name, with the pixels it shaded if the card counts them. Not everything has a name.
    passes: BTreeMap<String, Option<f64>>,
}

#[derive(Resource)]
struct Bench {
    scene: String,
    report: PathBuf,
    seconds: f32,
    upscaler: Upscaler,
    costs: Option<Costs>,
    pace: Option<Pace>,
    camera: usize,
    stage: Stage,
    started: bool,
    /// Since this stretch began.
    elapsed: f32,
    /// Frames since then.
    pictures: usize,
    /// Since the last hitch, until the measurement begins. Then since that.
    calm: f32,
    measuring: bool,
    /// Whether shaders were missing when the frames began to be timed.
    incomplete: bool,
    /// When this stretch began, to leave out passes only an earlier camera had.
    since: Instant,
    /// The camera being measured.
    result: Measured,
    /// The report so far.
    text: String,
    /// What the card or its driver said about our shaders. Nothing measured without them is worth much.
    refused: Vec<String>,
    /// Pictures the screen shows per second.
    rate: Option<f32>,
    /// Since the first camera.
    running: f32,
    watch: Watch,
    /// The size every picture should have.
    size: Option<(u32, u32)>,
    /// How often this camera has started over.
    restarts: usize,
    /// Notes for a camera that starts over.
    again: Vec<String>,
}

/// Pictures that really went to the window. A hidden window gets none, and then frames are quick for no good reason.
#[derive(Resource, Clone, Default)]
struct Shown(Arc<AtomicU64>);

fn count_shown(shown: Res<Shown>, windows: Query<&ExtractedWindow>) {
    if windows.iter().any(|window| window.swap_chain_texture_view.is_some()) {
        shown.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// Without a window to wait for, the program runs through thousands of pictures a second that nobody sees. Bevy
/// prepares a timer for each, faster than the card gives them back, until a Mac has no more of them and gives up.
fn wait_for_the_window(
    shown: Res<Shown>,
    device: Option<Res<RenderDevice>>,
    mut last: Local<u64>,
    mut since: Local<Option<Instant>>,
) {
    memory::still_alive();
    let shown = shown.0.load(Ordering::Relaxed);
    if shown != std::mem::replace(&mut *last, shown) {
        *since = None;
    }
    if since.get_or_insert_with(Instant::now).elapsed().as_secs_f32() > NO_PICTURES {
        std::thread::sleep(Duration::from_millis(100));
        // Whatever the card is done with only comes back when someone asks.
        if let Some(device) = device {
            let _ = device.poll(wgpu::PollType::Poll);
        }
    }
}

/// Notices when nobody can see the window.
#[derive(Default)]
struct Watch {
    last: u64,
    /// Frames and seconds since the last picture went to the window. Drawing runs a little behind, more so while
    /// things load.
    missing: (u32, f32),
    /// Whether any picture has reached the window yet. A new window takes a moment to appear.
    appeared: bool,
    /// Seconds spent waiting for that.
    waited: f32,
    occluded: bool,
    /// Seconds, for the camera being measured.
    hidden: f32,
    /// The same, with no frame counted for more than [`LONGEST_FRAME`].
    surely_hidden: f32,
}

impl Watch {
    /// Whether the window is hidden now.
    fn look(&mut self, shown: u64, occluded: Option<bool>, frame: f32) -> bool {
        self.missing =
            if shown == self.last { (self.missing.0 + 1, self.missing.1 + frame.min(LONGEST_FRAME)) } else { (0, 0.0) };
        self.last = shown;
        self.appeared |= shown > 0;
        self.occluded = occluded.unwrap_or(self.occluded);
        // Several frames, because one slow frame can take seconds.
        self.appeared && (self.occluded || (self.missing.0 > 3 && self.missing.1 > NO_PICTURES))
    }

    /// Counts a frame of a hidden window. Whether it is time to tell someone.
    fn hide(&mut self, frame: f32) -> bool {
        let before = self.surely_hidden;
        self.hidden += frame;
        self.surely_hidden += frame.min(LONGEST_FRAME);
        before < TELL_HIDDEN && self.surely_hidden >= TELL_HIDDEN
    }

    /// The window can be seen. Whether it was hidden before.
    fn show(&mut self) -> bool {
        self.surely_hidden = 0.0;
        std::mem::take(&mut self.hidden) > 0.0
    }
}

/// What to say about a camera that starts over. Nothing if nothing had been measured yet: then nothing was spoiled.
fn why_again(measured: bool, resized: bool) -> Option<String> {
    let why = if resized { "the window changed its size" } else { "the window was hidden" };
    measured.then(|| format!("measured again, because {why}"))
}

/// Keeps each problem once, for the top of the report.
fn refuse(refused: &mut Vec<String>, broken: &[String]) {
    for problem in broken {
        if !refused.contains(problem) {
            refused.push(problem.clone());
        }
    }
}

impl Bench {
    fn whole(&self) -> String {
        if self.refused.is_empty() {
            return self.text.clone();
        }
        format!("{REFUSED}\n{}\n\n{}", self.refused.join("\n"), self.text)
    }

    /// Adds to the report. It is saved each time, so that something is left if the benchmark ends too early.
    fn add(&mut self, text: &str) {
        print!("{text}");
        self.text += text;
        if let Err(error) = std::fs::write(&self.report, format!("{UNFINISHED}\n\n{}", self.whole())) {
            eprintln!("{}: {error}", self.report.display());
        }
    }

    /// Saves the report without the line that says it isn't finished.
    fn finish(&self) -> AppExit {
        match std::fs::write(&self.report, self.whole()) {
            Ok(()) => {
                println!("\nsaved in {}", self.report.display());
                // On GitHub's Windows machine the program was still there minutes later. Nothing is left to do.
                std::thread::spawn(|| {
                    std::thread::sleep(LONGEST_GOODBYE);
                    println!("The window didn't close by itself, so it was made to.");
                    std::process::exit(0);
                });
                AppExit::Success
            }
            Err(error) => {
                eprintln!("{}: {error}", self.report.display());
                AppExit::error()
            }
        }
    }
}

/// Before the names of shaders that never became ready.
const REFUSED: &str = "ERROR: A SHADER WAS REFUSED. Whatever it draws was missing from the pictures.";
/// First line of a report until the benchmark is done.
const UNFINISHED: &str = "NOT FINISHED. Please run the benchmark again.";

/// Leaves a note in the place of the report, so that an older one can't be taken for a new one. Fails if nothing
/// can be saved there, before anyone has waited, or if another benchmark is running: they would slow each other down.
/// Call it before anything else can fail, and keep what it returns until the end.
pub fn begin(report: &Path) -> Result<Option<File>, String> {
    begin_alone(report, &std::env::temp_dir().join("game-engine-benchmark.lock"))
}

fn begin_alone(report: &Path, lock: &Path) -> Result<Option<File>, String> {
    let alone = File::create(lock).ok();
    if alone.as_ref().is_some_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock))) {
        return Err("The benchmark is already running in another window.".into());
    }
    std::fs::write(report, format!("{UNFINISHED}\n")).map_err(|e| {
        format!("The report can't be saved in {}: {e}. Move the folder somewhere else and try again.", report.display())
    })?;
    Ok(alone)
}

/// Fails if the benchmark ended without a report.
pub fn finished(report: &Path) -> Result<(), String> {
    match std::fs::read_to_string(report) {
        Ok(text) if !text.starts_with(UNFINISHED) => Ok(()),
        _ => Err("The benchmark was stopped before it was done.".into()),
    }
}

impl Plugin for Benchmark {
    fn build(&self, app: &mut App) {
        memory::guard();
        app.insert_resource(Bench {
            scene: self.scene.clone(),
            report: self.report.clone(),
            seconds: self.seconds,
            upscaler: self.upscaler,
            costs: self.costs,
            pace: self.pace,
            camera: 0,
            stage: Stage::Frames,
            started: false,
            elapsed: 0.0,
            pictures: 0,
            calm: 0.0,
            measuring: false,
            incomplete: false,
            since: Instant::now(),
            result: Measured::default(),
            text: String::new(),
            refused: Vec::new(),
            rate: None,
            running: 0.0,
            watch: Watch::default(),
            size: None,
            restarts: 0,
            again: Vec::new(),
        })
        .add_plugins((RenderDiagnosticsPlugin, GpuTimePlugin, WatchShaders, extra::ExtraPlugin))
        .add_systems(Update, measure.before(SceneSet::Camera).run_if(not(resource_exists::<extra::Extra>)))
        .add_systems(Last, wait_for_the_window);
        let shown = Shown::default();
        app.insert_resource(shown.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(shown).add_systems(
                RenderGraph,
                count_shown.after(RenderGraphSystems::Begin).before(RenderGraphSystems::Submit),
            );
        }
    }
}

/// Only the sea is drawn everywhere and yet casts no shadow.
type Sea = (With<Mesh3d>, With<NoFrustumCulling>, With<NotShadowCaster>);

type OnScreen = (&'static Window, Option<&'static OnMonitor>);
type Drawing = (&'static Camera, &'static RenderTarget, Has<SceneCamera>);

#[allow(clippy::too_many_arguments)]
fn measure(
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    data: Res<SceneData>,
    (status, arrivals): (Res<SceneStatus>, Res<Arrivals>),
    stats: Res<LastStats>,
    gpu: Res<GpuTimes>,
    diagnostics: Res<DiagnosticsStore>,
    look: Res<Look>,
    adapter: Res<RenderAdapterInfo>,
    (textures, drawn_sea): (Option<Res<CompressedImageFormatSupport>>, Option<Res<SeaDrawn>>),
    (window, drawing): (Single<OnScreen, With<PrimaryWindow>>, Query<Drawing>),
    (monitors, shown, mut occluded): (Query<(Entity, &Monitor)>, Res<Shown>, MessageReader<WindowOccluded>),
    (main, render): (Res<MainThread>, Res<RenderThread>),
    (sea, surfaces, shaders): (Query<Entity, Sea>, Res<Made>, Res<ShaderProblems>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let bench = &mut *bench;
    // Also while loading, because Bevy forgets a message nobody reads.
    let occluded = occluded.read().last().map(|now| now.occluded);
    let hidden = bench.watch.look(shown.0.load(Ordering::Relaxed), occluded, time.delta_secs());
    let problem = match &*status {
        SceneStatus::Ready => arrivals.problem.as_ref(),
        SceneStatus::Loading => return,
        SceneStatus::Failed(problem) => Some(problem),
    };
    if let Some(problem) = problem {
        eprintln!("the scene can't be drawn: {problem}");
        exit.write(AppExit::error());
        return;
    }
    let (window, on) = *window;
    bench.running += time.delta_secs();
    let Some(camera) = data.scenario.cameras.get(bench.camera) else {
        for sea in &sea {
            commands.entity(sea).insert(RenderLayers::layer(0));
        }
        if bench.pace.is_some() {
            exit.write(bench.finish());
            return;
        }
        let kind = match data.scenario.characters.iter().any(|person| person.model.is_some()) {
            true => extra::Kind::People,
            false if surfaces.any() => extra::Kind::Surfaces,
            false => extra::Kind::Plain,
        };
        let cameras: Vec<_> = data.scenario.cameras.iter().map(|camera| camera.name.as_str()).collect();
        commands.insert_resource(match bench.costs {
            Some(costs) => extra::Extra::costs(&cameras, costs),
            None => extra::Extra::new(&cameras, kind),
        });
        return;
    };
    if !bench.started {
        bench.started = true;
        (bench.elapsed, bench.pictures, bench.calm, bench.measuring) = (0.0, 0, 0.0, false);
        bench.since = Instant::now();
        if bench.stage == Stage::Frames {
            println!("camera {} of {}: {}", bench.camera + 1, data.scenario.cameras.len(), camera.name);
            commands.insert_resource(ActiveCamera(camera.name.clone()));
            let timer = gpu.supported();
            let notes = std::mem::take(&mut bench.again);
            bench.result = Measured { camera: camera.name.clone(), timer, notes, ..default() };
        }
        // Its `Visibility` belongs to the water, which sets it every frame. No camera looks at layer 31.
        let layer = if bench.stage == Stage::WithoutSea { 31 } else { 0 };
        for sea in &sea {
            commands.entity(sea).insert(RenderLayers::layer(layer));
        }
        return;
    }
    let frame = time.delta_secs().max(f32::EPSILON);
    if !bench.watch.appeared {
        // Measuring now would time frames that nobody draws.
        bench.watch.waited += frame;
        if bench.watch.waited > LONGEST_HIDDEN {
            eprintln!("No picture ever reached the window, so nothing could be measured.");
            exit.write(AppExit::error());
        }
        return;
    }
    if hidden {
        // Not at once, because a Mac takes a moment to show a new window.
        if bench.watch.hide(frame) {
            println!("The window can't be seen. Bring it to the front: this camera will be measured again.");
        }
        if bench.watch.hidden > LONGEST_HIDDEN {
            eprintln!("The window stayed hidden, so nothing could be measured.");
            exit.write(AppExit::error());
        }
        return;
    }
    // Not sooner: only a window that is really there knows its screen.
    if bench.text.is_empty() {
        // The one the window is on comes first.
        let mut screens: Vec<_> = monitors.iter().collect();
        screens.sort_by_key(|(screen, _)| on.is_none_or(|on| on.0 != *screen));
        bench.rate = screens.first().and_then(|(_, screen)| screen.refresh_rate_millihertz).map(|r| r as f32 / 1000.0);
        let screens = screens.iter().map(|(_, screen)| describe_screen(screen)).collect::<Vec<_>>().join("; ");
        let mut text = header(bench, &data, &look, &adapter, &picture(window, &drawing), &screens);
        if let Some(textures) = textures {
            text += &format!("small textures: {}\n", texture_formats(textures.0));
        }
        text += &format!("sea: {}\n", drawn_sea.map_or("none", |sea| sea.0));
        if bench.rate.is_none() {
            text += "The screen's rate is unknown, so nobody can tell whether it holds the machine back.\n";
        }
        if !gpu.supported() {
            text += "graphics card time: this card or driver has no timer\n";
        }
        bench.add(&text);
        if bench.costs.is_some() {
            bench.camera = data.scenario.cameras.len();
            return;
        }
    }
    let size = (window.physical_width(), window.physical_height());
    let resized = bench.size.replace(size).is_some_and(|before| before != size);
    if bench.watch.show() || resized {
        // From the start, because everything measured since may be wrong.
        let mut notes = std::mem::take(&mut bench.result.notes);
        let measured = bench.measuring || bench.stage != Stage::Frames;
        notes.extend(why_again(measured, resized));
        (bench.stage, bench.started) = (Stage::Frames, false);
        gpu.measure(false);
        bench.restarts += 1;
        if bench.restarts > MOST_RESTARTS {
            bench.result = Measured { camera: camera.name.clone(), gave_up: true, ..default() };
            bench.camera += 1;
            bench.restarts = 0;
            let text = describe(&mut bench.result, look.quality, bench.rate);
            bench.add(&text);
        } else {
            bench.again = notes;
        }
        return;
    }
    bench.elapsed += frame;
    bench.pictures += 1;
    bench.calm += frame;
    let (at, paced) = (bench.calm, bench.pace.is_some());
    let result = &mut bench.result;
    if !bench.measuring {
        let ready = match bench.stage {
            Stage::Frames => {
                let unprepared = !shaders.list().is_empty() || bench.pictures < FEWEST_BEFORE;
                if frame > HITCH || unprepared {
                    bench.calm = 0.0;
                }
                let longest = if unprepared { LONGEST_SHADERS } else { LONGEST_SETTLE };
                (bench.calm >= SETTLE && !unprepared) || bench.elapsed >= longest
            }
            _ => bench.elapsed >= PARTS_SETTLE,
        };
        if ready {
            let broken = shaders.list();
            bench.incomplete = !broken.is_empty();
            refuse(&mut bench.refused, &broken);
            if bench.stage == Stage::Frames && bench.calm < SETTLE {
                result.notes.push(format!("frames never got steady in {LONGEST_SETTLE:.0} s before this"));
            }
            (bench.measuring, bench.calm) = (true, 0.0);
            gpu.measure(bench.stage != Stage::Frames);
        }
        return;
    }
    let done = if bench.stage == Stage::Frames {
        result.frames.push(frame * 1000.0);
        if paced {
            result.pictures.push(slow::Picture::new(frame * 1000.0, at, &main, &render));
        }
        if !window.focused {
            result.unfocused += frame;
        }
        bench.calm >= bench.seconds
    } else {
        bench.calm >= PARTS_SECONDS && (gpu.count() >= FEWEST_PICTURES || bench.calm >= LONGEST_PARTS)
    };
    if !done {
        return;
    }
    bench.stage = match bench.stage {
        Stage::Frames => {
            // Asked at both ends, because a shader can also be missing later.
            let broken = shaders.list();
            if bench.incomplete || !broken.is_empty() {
                eprintln!("{}", broken.join("\n"));
                refuse(&mut bench.refused, &broken);
                result.notes.push("NOT VALID, parts of the picture are missing: their shaders weren't ready".into());
            }
            result.stats = stats.get();
            result.passes = passes(&diagnostics, bench.since);
            if gpu.supported() && bench.pace.is_none() { Stage::Parts } else { Stage::Frames }
        }
        Stage::Parts => {
            (result.parts, result.faults) = gpu.take();
            Stage::WithoutSea
        }
        Stage::WithoutSea => {
            // If nothing disappeared, the difference would only be noise.
            if stats.get().view.triangles < result.stats.view.triangles {
                result.without_sea = gpu.take().0;
            }
            Stage::Frames
        }
    };
    gpu.measure(false);
    bench.started = false;
    if bench.stage == Stage::Frames {
        bench.camera += 1;
        bench.restarts = 0;
        // With a pace the screen is meant to hold the machine back, so that is no warning.
        let text = describe(&mut bench.result, look.quality, bench.rate.filter(|_| bench.pace.is_none()));
        bench.add(&text);
        if let Some(pace) = bench.pace {
            let text = pace.describe(&bench.result.frames, &picture(window, &drawing), bench.rate)
                + &slow::describe(&bench.result.pictures);
            bench.add(&text);
        }
    }
}

/// Every pass Bevy has timed after `since`.
fn passes(diagnostics: &DiagnosticsStore, since: Instant) -> BTreeMap<String, Option<f64>> {
    let mut passes = BTreeMap::new();
    for diagnostic in diagnostics.iter() {
        if diagnostic.measurement().is_none_or(|measured| measured.time < since) {
            continue;
        }
        let path = diagnostic.path().as_str();
        let Some((name, what)) = path.strip_prefix("render/").and_then(|path| path.rsplit_once('/')) else { continue };
        let pixels = passes.entry(name.to_owned()).or_insert(None);
        if what == "fragment_shader_invocations" {
            *pixels = diagnostic.value();
        }
    }
    passes
}

/// Which compressed textures the card reads. PCs need BC and phones ASTC. Macs may read both.
fn texture_formats(formats: CompressedImageFormats) -> String {
    let known = [("BC", CompressedImageFormats::BC), ("ASTC", CompressedImageFormats::ASTC_LDR)];
    let read: Vec<_> = known.iter().filter(|(_, format)| formats.contains(*format)).map(|(name, _)| *name).collect();
    if read.is_empty() { "none".into() } else { read.join(" and ") }
}

fn describe_screen(screen: &Monitor) -> String {
    // Not its name, which can hold a serial number.
    let rate = screen.refresh_rate_millihertz.map_or("unknown rate".into(), |r| format!("{:.0} Hz", r as f32 / 1000.0));
    format!("{} x {} at {rate}, scale {}", screen.physical_width, screen.physical_height, screen.scale_factor)
}

/// How large the picture is and how many dots of it are drawn, as the cameras have it and not as anyone asked for.
fn picture(window: &Window, cameras: &Query<Drawing>) -> String {
    let full = window.physical_size();
    let (mut finished, mut drawn) = (full, None);
    for (camera, target, scene) in cameras {
        let Some(size) = camera.physical_target_size() else { continue };
        if scene {
            drawn = Some(size);
        }
        if matches!(target, RenderTarget::Window(_)) {
            finished = size;
        }
    }
    dots(full, finished, drawn.unwrap_or(finished))
}

fn dots(full: UVec2, finished: UVec2, drawn: UVec2) -> String {
    let count = |size: UVec2| size.as_vec2().element_product();
    let mut text = format!("{} x {}", full.x, full.y);
    if finished != full {
        text += &format!(" stretched from {} x {}", finished.x, finished.y);
    }
    let share = 100.0 * count(drawn) / count(full);
    text + &format!(" ({share:.0}% of the dots drawn: {} x {})", drawn.x, drawn.y)
}

/// About the machine and the scene. Nothing that tells who owns it: this text is pasted in public.
fn header(
    bench: &Bench,
    data: &SceneData,
    look: &Look,
    adapter: &RenderAdapterInfo,
    picture: &str,
    screens: &str,
) -> String {
    let machine = SystemInfo::default();
    let missing = if data.stand_ins.is_empty() { "none".into() } else { data.stand_ins.join(", ") };
    let mut text = format!(
        "Benchmark 3\nscene: {}\nmodels missing, drawn as collision shapes: {missing}\ncommit: {}\n",
        bench.scene,
        option_env!("ENG_COMMIT").unwrap_or("unknown"),
    );
    text += &format!(
        "system: {} {}\nchip: {}, {} cores\nmemory: {}\n",
        machine.os.trim(),
        std::env::consts::ARCH,
        machine.cpu.trim(),
        machine.core_count,
        machine.memory,
    );
    text += &format!("graphics: {} ({}, {:?})\n", adapter.name, adapter.backend, adapter.device_type);
    text += &format!(
        "power: {}\nscreen: {screens}\npicture: {picture}, {:?}, {:?}, waiting for the screen: {}\nupscaler: {:?}\n",
        power(),
        look.quality,
        look.light,
        if bench.pace.is_some_and(|pace| pace.waits) { "asked to" } else { "asked not to" },
        bench.upscaler,
    );
    text += "Milestone 2's speed gate is for 2560 x 1600 in Beautiful and Smooth. This can't judge it.\n";
    if format!("{:?}", adapter.device_type) == "Cpu" {
        text += "NOT A SPEED MEASUREMENT: this machine draws without a graphics card.\n";
    } else if adapter.name.to_lowercase().contains("virtual") {
        text += "NOT A SPEED MEASUREMENT: this is a virtual machine's graphics card.\n";
    }
    text
}

/// Laptops are slower on their battery. Only asked where it is easy.
fn power() -> String {
    let ask = |options: &[&str]| {
        let output = std::process::Command::new("pmset").args(options).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    if !cfg!(target_os = "macos") {
        return "unknown".into();
    }
    // Only yes and no: the full answer names the battery.
    let source = match ask(&["-g", "batt"]) {
        Some(text) if text.contains("AC Power") => "charger",
        Some(text) if text.contains("Battery Power") => "BATTERY, plug in the charger for a fair result",
        _ => "unknown",
    };
    let saving = ask(&["-g"]).is_some_and(|text| {
        text.lines().any(|line| line.trim().strip_prefix("lowpowermode").is_some_and(|value| value.trim() == "1"))
    });
    format!("{source}{}", if saving { ", LOW POWER MODE is on" } else { "" })
}

/// Whether a frame takes as long as the screen shows 1, 2 or 3 of its pictures.
fn held_back(frame: f32, rate: f32) -> bool {
    [1.0, 2.0, 3.0].iter().any(|pictures| (frame * rate / 1000.0 / pictures - 1.0).abs() < 0.03)
}

/// The value that `part` of `sorted` stays below.
fn share(sorted: &[f32], part: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * part).round() as usize]
}

/// The middle value of each part, and of the whole.
fn middles(times: &Times) -> Option<([f32; PARTS.len()], f32)> {
    let middle = |mut values: Vec<f32>| {
        values.sort_by(f32::total_cmp);
        share(&values, 0.5)
    };
    (!times.is_empty()).then(|| {
        let parts = std::array::from_fn(|part| middle(times.iter().map(|picture| picture[part]).collect()));
        (parts, middle(times.iter().map(|picture| picture.iter().sum()).collect()))
    })
}

/// `rate` is how many pictures the screen shows per second.
fn describe(result: &mut Measured, quality: Quality, rate: Option<f32>) -> String {
    if result.gave_up {
        return format!("\ncamera {}: {GAVE_UP}\n", result.camera);
    }
    let frames = &mut result.frames;
    if frames.is_empty() {
        return format!("\ncamera {}: NOT MEASURED, not one frame was finished\n", result.camera);
    }
    frames.sort_by(f32::total_cmp);
    let mean = frames.iter().sum::<f32>() / frames.len() as f32;
    let mut text =
        format!("\ncamera {}: {:.1} FPS on average, {} frames\n", result.camera, 1000.0 / mean, frames.len());
    let (half, most, nearly, worst) =
        (share(frames, 0.5), share(frames, 0.95), share(frames, 0.99), share(frames, 1.0));
    writeln!(text, "  whole frame: median {half:.1} ms, 95% {most:.1}, 99% {nearly:.1}, worst {worst:.1}").unwrap();
    if let Some(rate) = rate.filter(|&rate| held_back(half, rate)) {
        writeln!(text, "  MAYBE HELD BACK: this fits the screen's {rate:.0} Hz. The machine may be faster").unwrap();
    }
    if let Some((parts, whole)) = middles(&result.parts) {
        writeln!(text, "  graphics card: {whole:.2} ms, median of {} pictures", result.parts.len()).unwrap();
        for (name, part) in PARTS.iter().zip(parts) {
            writeln!(text, "    {part:6.2} {name}").unwrap();
        }
        if let Some((_, without)) = middles(&result.without_sea) {
            writeln!(text, "    {:6.2} of all that is the sea", whole - without).unwrap();
        } else {
            writeln!(text, "    the sea alone: NOT MEASURED, it couldn't be hidden").unwrap();
        }
    }
    if result.timer && result.parts.is_empty() {
        writeln!(text, "  graphics card time: NOT MEASURED, the timer gave no usable times").unwrap();
    }
    for note in &result.notes {
        writeln!(text, "  note: {note}").unwrap();
    }
    if result.unfocused > 0.0 {
        writeln!(text, "  note: this window wasn't the active one for {:.0} s", result.unfocused.ceil()).unwrap();
    }
    if result.faults.pictures() > 0 {
        writeln!(text, "  not every picture could be timed: {}", result.faults).unwrap();
    }
    let Stats { view, shadows, texture_bytes } = &result.stats;
    let megabytes = *texture_bytes as f64 / (1 << 20) as f64;
    writeln!(
        text,
        "  triangles {} + {} in shadows, draws {} + {}, textures {megabytes:.1} MB",
        view.triangles, shadows.triangles, view.draws, shadows.draws
    )
    .unwrap();
    let shaded: Vec<f64> = result.passes.values().flatten().copied().collect();
    let pixels = match shaded.iter().sum::<f64>() {
        _ if shaded.is_empty() => "this card doesn't count them".into(),
        sum => format!("{:.2} million", sum / 1e6),
    };
    writeln!(text, "  kinds of passes Bevy names: {}", result.passes.len()).unwrap();
    writeln!(text, "  pixels shaded in those: {pixels}. Shadows, tones, smooth edges and the last copy aren't in it")
        .unwrap();
    let over = result.stats.over_budget(quality);
    let verdict = if over.is_empty() { "within budget".into() } else { format!("OVER BUDGET: {}", over.join("; ")) };
    writeln!(text, "  {verdict}").unwrap();
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Cost;

    fn result() -> Measured {
        let mut frames = vec![10.0; 99];
        frames.insert(0, 110.0);
        let stats = Stats { view: Cost { triangles: 500_000, draws: 10 }, ..Stats::default() };
        Measured { camera: "deck".into(), frames, stats, ..default() }
    }

    #[test]
    fn a_report_shows_slow_frames_and_broken_budgets() {
        let text = describe(&mut result(), Quality::Low, None);
        assert!(text.contains("90.9 FPS") && text.contains("median 10.0 ms") && text.contains("worst 110.0"), "{text}");
        assert!(text.contains("OVER BUDGET: 500000 triangles, budget 400000"), "{text}");
        assert!(text.contains("this card doesn't count them") && !text.contains("graphics card:"), "{text}");
        assert!(describe(&mut result(), Quality::Medium, None).contains("within budget"));
        assert!(describe(&mut result(), Quality::Low, Some(100.0)).contains("HELD BACK"));
        assert!(!describe(&mut result(), Quality::Low, Some(60.0)).contains("HELD BACK"));
    }

    #[test]
    fn the_report_says_how_many_dots_are_drawn() {
        let full = UVec2::new(2560, 1440);
        assert_eq!(dots(full, full, full), "2560 x 1440 (100% of the dots drawn: 2560 x 1440)");
        let text = dots(2 * full, full, UVec2::new(1708, 960));
        assert_eq!(text, "5120 x 2880 stretched from 2560 x 1440 (11% of the dots drawn: 1708 x 960)");
    }

    #[test]
    fn every_second_or_third_picture_is_noticed_too() {
        assert!([16.7, 33.4, 50.0].iter().all(|&frame| held_back(frame, 60.0)));
        assert!([10.0, 20.0, 40.0, 70.0].iter().all(|&frame| !held_back(frame, 60.0)));
    }

    #[test]
    fn only_a_spoiled_measurement_is_mentioned() {
        assert_eq!(why_again(false, false), None, "a Mac showing its new window is no news");
        assert!(why_again(true, false).unwrap().contains("hidden") && why_again(true, true).unwrap().contains("size"));
    }

    #[test]
    fn a_hidden_window_is_noticed() {
        let mut watch = Watch::default();
        assert!((0..9).all(|_| !watch.look(0, Some(true), 1.0)), "a new window takes a moment");
        assert!((1..9).all(|shown| !watch.look(shown, Some(false), 0.1)), "every frame shows a picture");
        assert!((0..9).all(|_| !watch.look(8, None, 0.1)), "drawing may run behind");
        assert!(!watch.look(9, None, 5.0) && !watch.look(9, None, 5.0), "slow frames alone are no reason");
        assert!((0..30).any(|_| watch.look(9, None, 0.1)), "no pictures any more");
        assert!(!watch.look(10, None, 0.1));
        assert!(!watch.look(10, None, 9.0) && !watch.look(10, None, 0.1), "one very slow frame is no reason");
        assert!(!watch.look(10, None, 0.1) && !watch.look(10, None, 0.1) && !watch.look(11, None, 0.1));
        assert!(watch.look(11, Some(true), 0.1) && watch.look(12, None, 0.1) && !watch.look(13, Some(false), 0.1));
    }

    #[test]
    fn one_slow_frame_raises_no_alarm() {
        let mut watch = Watch::default();
        assert!(!watch.hide(9.0) && watch.hidden == 9.0);
        assert!(watch.show() && !watch.show());
        assert_eq!((0..40).filter(|_| watch.hide(0.1)).count(), 1, "said once");
    }

    #[test]
    fn a_missing_shader_is_named_once() {
        let mut refused = Vec::new();
        refuse(&mut refused, &["pipeline sea: no".into()]);
        refuse(&mut refused, &["pipeline sea: no".into(), "pipeline sky: no".into()]);
        assert_eq!(refused, ["pipeline sea: no", "pipeline sky: no"]);
    }

    #[test]
    fn an_older_report_cannot_be_taken_for_a_new_one() {
        let report = std::env::temp_dir().join(format!("benchmark-{}.txt", std::process::id()));
        std::fs::write(&report, "an older one").unwrap();
        // Not the usual lock: a real benchmark may be running.
        let lock = report.with_extension("lock");
        let first = begin_alone(&report, &lock).unwrap();
        assert!(begin_alone(&report, &lock).unwrap_err().contains("already running"));
        drop(first);
        assert!(finished(&report).is_err());
        std::fs::write(&report, "Benchmark 3").unwrap();
        assert!(finished(&report).is_ok());
        assert!(begin_alone(Path::new("no/such/folder/report.txt"), &lock).is_err());
        for file in [&report, &lock] {
            std::fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn a_timer_without_times_says_so() {
        let text = describe(&mut Measured { timer: true, ..result() }, Quality::Low, None);
        assert!(text.contains("NOT MEASURED, the timer gave no usable times") && !text.contains("0.00"), "{text}");
    }

    #[test]
    fn a_report_shows_the_cards_work_and_the_seas_share() {
        let (parts, without_sea) = (vec![[1.0; PARTS.len()]; 3], vec![[0.5; PARTS.len()]; 3]);
        let passes = [("a".into(), Some(1.5e6)), ("b".into(), None)].into();
        let text = describe(&mut Measured { parts, without_sea, passes, ..result() }, Quality::Low, None);
        assert!(text.contains("graphics card: 5.00 ms") && text.contains("2.50 of all that is the sea"), "{text}");
        assert!(text.contains("names: 2") && text.contains("pixels shaded in those: 1.50 million"), "{text}");
    }

    #[test]
    fn a_sea_that_could_not_be_hidden_gets_no_time() {
        let text = describe(&mut Measured { parts: vec![[1.0; PARTS.len()]; 3], ..result() }, Quality::Low, None);
        assert!(text.contains("the sea alone: NOT MEASURED"), "{text}");
    }

    #[test]
    fn a_camera_without_frames_is_said_to_be_unmeasured() {
        assert!(describe(&mut Measured::default(), Quality::Low, None).contains("NOT MEASURED"));
        let gave_up = Measured { gave_up: true, ..result() };
        assert_eq!(describe(&mut { gave_up }, Quality::Low, None), format!("\ncamera deck: {GAVE_UP}\n"));
    }
}
