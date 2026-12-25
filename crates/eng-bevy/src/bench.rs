//! The fixed benchmark: every camera of a scenario for a few seconds, then a text report to paste in chat.

use crate::{
    gputime::{GpuTimePlugin, GpuTimes, PARTS, Times},
    look::{Look, Quality},
    models::SceneStatus,
    scene::{ActiveCamera, SceneData, SceneSet},
    stats::{LastStats, Stats},
};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers},
    diagnostic::{DiagnosticsStore, SystemInfo},
    image::{CompressedImageFormatSupport, CompressedImageFormats},
    light::NotShadowCaster,
    platform::time::Instant,
    prelude::*,
    render::{diagnostic::RenderDiagnosticsPlugin, renderer::RenderAdapterInfo},
    time::Real,
    window::{Monitor, PrimaryMonitor, PrimaryWindow},
};
use clap::ValueEnum;
use std::{collections::BTreeMap, fmt::Write, path::PathBuf};

/// A camera is measured after this long without a [`HITCH`], so that shaders and textures are ready.
const SETTLE: f32 = 2.0;
/// Seconds. A Mac preparing its shaders was seen to take nine for one frame.
const HITCH: f32 = 0.25;
/// Slow machines never get there, so don't wait longer than this.
const LONGEST_SETTLE: f32 = 20.0;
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

pub struct Benchmark {
    pub report: PathBuf,
    /// How long whole frames are timed, per camera.
    pub seconds: f32,
    pub upscaler: Upscaler,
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

#[derive(Default)]
struct Measured {
    camera: String,
    /// Milliseconds.
    frames: Vec<f32>,
    parts: Times,
    without_sea: Times,
    unusable: usize,
    stats: Stats,
    /// Name of each pass, and how many pixels it shaded if the card counts them.
    passes: BTreeMap<String, Option<f64>>,
}

#[derive(Resource)]
struct Bench {
    scene: String,
    report: PathBuf,
    seconds: f32,
    upscaler: Upscaler,
    camera: usize,
    stage: Stage,
    started: bool,
    /// Since this stretch began.
    elapsed: f32,
    /// Since the last hitch, until the measurement begins. Then since that.
    calm: f32,
    measuring: bool,
    /// When this stretch began, to leave out passes only an earlier camera had.
    since: Instant,
    results: Vec<Measured>,
}

impl Plugin for Benchmark {
    fn build(&self, app: &mut App) {
        app.insert_resource(Bench {
            scene: self.scene.clone(),
            report: self.report.clone(),
            seconds: self.seconds,
            upscaler: self.upscaler,
            camera: 0,
            stage: Stage::Frames,
            started: false,
            elapsed: 0.0,
            calm: 0.0,
            measuring: false,
            since: Instant::now(),
            results: Vec::new(),
        })
        .add_plugins((RenderDiagnosticsPlugin, GpuTimePlugin))
        .add_systems(Update, measure.before(SceneSet::Camera));
    }
}

/// Only the sea is drawn everywhere and yet casts no shadow.
type Sea = (With<Mesh3d>, With<NoFrustumCulling>, With<NotShadowCaster>);

#[allow(clippy::too_many_arguments)]
fn measure(
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    data: Res<SceneData>,
    status: Res<SceneStatus>,
    stats: Res<LastStats>,
    gpu: Res<GpuTimes>,
    diagnostics: Res<DiagnosticsStore>,
    look: Res<Look>,
    adapter: Res<RenderAdapterInfo>,
    textures: Option<Res<CompressedImageFormatSupport>>,
    window: Single<&Window, With<PrimaryWindow>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    sea: Query<Entity, Sea>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    match &*status {
        SceneStatus::Ready => {}
        SceneStatus::Loading => return,
        SceneStatus::Failed(problem) => {
            eprintln!("the scene can't be drawn: {problem}");
            exit.write(AppExit::error());
            return;
        }
    }
    let bench = &mut *bench;
    let Some(camera) = data.scenario.cameras.get(bench.camera) else {
        let mut screens: Vec<_> = monitors.iter().collect();
        screens.sort_by_key(|(_, main)| !main);
        let rate = screens.first().and_then(|(screen, _)| screen.refresh_rate_millihertz).map(|r| r as f32 / 1000.0);
        let screens = screens.iter().map(|(screen, _)| describe_screen(screen)).collect::<Vec<_>>().join("; ");
        let mut text = header(bench, &data, &look, &adapter, &window, &screens);
        if let Some(textures) = textures {
            text += &format!("small textures: {}\n", texture_formats(textures.0));
        }
        if !gpu.supported() {
            text += "graphics card time: this card or driver has no timer\n";
        }
        for result in &mut bench.results {
            text += &describe(result, look.quality, rate);
        }
        print!("{text}");
        exit.write(match std::fs::write(&bench.report, &text) {
            Ok(()) => {
                println!("\nsaved in {}", bench.report.display());
                AppExit::Success
            }
            Err(error) => {
                eprintln!("{}: {error}", bench.report.display());
                AppExit::error()
            }
        });
        return;
    };
    if !bench.started {
        bench.started = true;
        (bench.elapsed, bench.calm, bench.measuring) = (0.0, 0.0, false);
        bench.since = Instant::now();
        if bench.stage == Stage::Frames {
            println!("camera {} of {}: {}", bench.camera + 1, data.scenario.cameras.len(), camera.name);
            commands.insert_resource(ActiveCamera(camera.name.clone()));
            bench.results.push(Measured { camera: camera.name.clone(), ..default() });
        }
        // Its `Visibility` belongs to the water, which sets it every frame. No camera looks at layer 31.
        let layer = if bench.stage == Stage::WithoutSea { 31 } else { 0 };
        for sea in &sea {
            commands.entity(sea).insert(RenderLayers::layer(layer));
        }
        return;
    }
    let frame = time.delta_secs().max(f32::EPSILON);
    bench.elapsed += frame;
    bench.calm += frame;
    let result = bench.results.last_mut().unwrap();
    if !bench.measuring {
        let ready = match bench.stage {
            Stage::Frames => {
                if frame > HITCH {
                    bench.calm = 0.0;
                }
                bench.calm >= SETTLE || bench.elapsed >= LONGEST_SETTLE
            }
            _ => bench.elapsed >= PARTS_SETTLE,
        };
        if ready {
            (bench.measuring, bench.calm) = (true, 0.0);
            gpu.measure(bench.stage != Stage::Frames);
        }
        return;
    }
    let done = if bench.stage == Stage::Frames {
        result.frames.push(frame * 1000.0);
        bench.calm >= bench.seconds
    } else {
        bench.calm >= PARTS_SECONDS && (gpu.count() >= FEWEST_PICTURES || bench.calm >= LONGEST_PARTS)
    };
    if !done {
        return;
    }
    bench.stage = match bench.stage {
        Stage::Frames => {
            result.stats = stats.get();
            result.passes = passes(&diagnostics, bench.since);
            if gpu.supported() { Stage::Parts } else { Stage::Frames }
        }
        Stage::Parts => {
            (result.parts, result.unusable) = gpu.take();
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

/// About the machine and the scene. Nothing that tells who owns it: this text is pasted in public.
fn header(
    bench: &Bench,
    data: &SceneData,
    look: &Look,
    adapter: &RenderAdapterInfo,
    window: &Window,
    screens: &str,
) -> String {
    let machine = SystemInfo::default();
    let missing = if data.stand_ins.is_empty() { "none".into() } else { data.stand_ins.join(", ") };
    let mut text = format!(
        "Benchmark 2\nscene: {}\nmodels missing, drawn as collision shapes: {missing}\ncommit: {}\n",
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
        "screen: {screens}\npicture: {} x {}, {:?}, {:?}\nupscaler: {:?}\n",
        window.physical_width(),
        window.physical_height(),
        look.quality,
        look.light,
        bench.upscaler,
    );
    if format!("{:?}", adapter.device_type) == "Cpu" {
        text += "NOT A SPEED MEASUREMENT: this machine draws without a graphics card.\n";
    } else if adapter.name.to_lowercase().contains("virtual") {
        text += "NOT A SPEED MEASUREMENT: this is a virtual machine's graphics card.\n";
    }
    text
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
    if let Some(rate) = rate.filter(|rate| (half * rate / 1000.0 - 1.0).abs() < 0.03) {
        writeln!(text, "  HELD BACK: exactly the screen's {rate:.0} Hz. The machine may be faster").unwrap();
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
    if result.unusable > 0 {
        writeln!(text, "  {} pictures had impossible times and weren't counted", result.unusable).unwrap();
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
    writeln!(text, "  passes {}, pixels shaded outside shadows: {pixels}", result.passes.len()).unwrap();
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
    fn a_report_shows_the_cards_work_and_the_seas_share() {
        let (parts, without_sea) = (vec![[1.0; PARTS.len()]; 3], vec![[0.5; PARTS.len()]; 3]);
        let passes = [("a".into(), Some(1.5e6)), ("b".into(), None)].into();
        let text = describe(&mut Measured { parts, without_sea, passes, ..result() }, Quality::Low, None);
        assert!(text.contains("graphics card: 5.00 ms") && text.contains("2.50 of all that is the sea"), "{text}");
        assert!(text.contains("passes 2, pixels shaded outside shadows: 1.50 million"), "{text}");
    }

    #[test]
    fn a_sea_that_could_not_be_hidden_gets_no_time() {
        let text = describe(&mut Measured { parts: vec![[1.0; PARTS.len()]; 3], ..result() }, Quality::Low, None);
        assert!(text.contains("the sea alone: NOT MEASURED"), "{text}");
    }

    #[test]
    fn a_camera_without_frames_is_said_to_be_unmeasured() {
        assert!(describe(&mut Measured::default(), Quality::Low, None).contains("NOT MEASURED"));
    }
}
