//! `cargo xtask view` runs this. Without the feature `dev` it is also what people download.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::{
    bench::{Benchmark, Upscaler, begin, finished},
    options::SceneOptions,
    view::{CONTROLS, ViewSettings, view},
};
use eng_sim::{Sim, SimApi, fake::FakeSim};
use std::path::PathBuf;

/// Play a scenario in a window.
#[derive(Parser)]
#[command(after_help = CONTROLS)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
    /// Measure speed at 1920 x 1080, write a report to this file and quit.
    #[arg(long)]
    benchmark: Option<PathBuf>,
    /// How long the benchmark times whole frames, for each camera. The graphics card takes 7 more.
    #[arg(long, default_value_t = 12.0)]
    seconds: f32,
    /// What enlarges the picture in the benchmark. Only `off` works so far.
    #[arg(long, value_enum, default_value_t, requires = "benchmark")]
    upscaler: Upscaler,
}

fn main() -> AppExit {
    let Args { scene, benchmark, seconds, upscaler } = Args::parse();
    if upscaler == Upscaler::Metalfx {
        eprintln!("MetalFX isn't built in yet, so nothing was measured. Leave out --upscaler to measure without it");
        return AppExit::error();
    }
    let benchmark = benchmark.map(|report| Benchmark { report, seconds, upscaler, scene: String::new() });
    #[cfg(feature = "dev")]
    if let Some(snapshot) = eng_bevy::snapshot::Snapshot::load(&scene.scenario) {
        return match snapshot {
            Ok(snapshot) => {
                let start = Some((snapshot.time, snapshot.eye));
                open(ViewSettings { scene: snapshot.options(), start, benchmark })
            }
            Err(error) => {
                eprintln!("{error}");
                AppExit::error()
            }
        };
    }
    open(ViewSettings { scene, start: None, benchmark })
}

fn open(settings: ViewSettings) -> AppExit {
    let report = settings.benchmark.as_ref().map(|benchmark| benchmark.report.clone());
    let failed = |problem: String| {
        eprintln!("{problem}");
        AppExit::error()
    };
    let _alone = match report.as_deref().map(begin).transpose() {
        Ok(alone) => alone,
        Err(problem) => return failed(problem),
    };
    let exit = if settings.scene.fake { run::<FakeSim>(settings) } else { run::<Sim>(settings) };
    match report.filter(|_| exit.is_success()).map(|report| finished(&report)) {
        Some(Err(problem)) => failed(problem),
        _ => exit,
    }
}

fn run<S: SimApi + Send + 'static>(settings: ViewSettings) -> AppExit {
    match S::load(&settings.scene.scenario).map_err(|e| e.to_string()).and_then(|sim| view(sim, settings)) {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}
